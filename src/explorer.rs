use std::cell::RefCell;
use std::error::Error;
use std::mem::size_of;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT,
    WPARAM,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationValuePattern, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RETURN, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GUITHREADINFO, GetClassNameW, GetForegroundWindow,
    GetGUIThreadInfo, GetMessageW, GetParent, HHOOK, KBDLLHOOKSTRUCT, MB_ICONERROR, MSG,
    MessageBoxW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_GETTEXT, WM_KEYDOWN, WM_SETTEXT,
};
use windows::core::{BSTR, Interface, PCWSTR, w};

use crate::path::{to_windows_path, valid_distribution};

const WSL_REGISTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";

struct Explorer {
    distribution: String,
    automation: IUIAutomation,
}

thread_local! {
    // The keyboard hook runs on the same thread as the message loop and the COM client.
    static EXPLORER: RefCell<Option<Explorer>> = const { RefCell::new(None) };
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let instance = unsafe { CreateMutexW(None, false, w!("Local\\WslExplorerPaths"))? };
    let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let _instance = Instance(instance);
    if already_running {
        return Ok(());
    }

    let distribution = distribution()?;
    let _com = Com::initialize()?;
    let automation: IUIAutomation = unsafe {
        let client: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        // A slow automation provider should not stall the keyboard hook indefinitely.
        client.SetConnectionTimeout(150)?;
        client.SetTransactionTimeout(150)?;
        client.cast()?
    };

    let module = unsafe { GetModuleHandleW(PCWSTR::null())? };
    let _hook = Hook(unsafe {
        SetWindowsHookExW(
            WH_KEYBOARD_LL,
            Some(keyboard_hook),
            Some(HINSTANCE(module.0)),
            0,
        )?
    });

    EXPLORER.with(|state| {
        *state.borrow_mut() = Some(Explorer {
            distribution,
            automation,
        });
    });
    let result = message_loop();
    EXPLORER.with(|state| {
        state.borrow_mut().take();
    });
    result
}

fn distribution() -> Result<String, Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let name = match (args.next(), args.next(), args.next()) {
        (None, None, None) => {
            let default = registry_string(WSL_REGISTRY, w!("DefaultDistribution")).map_err(
                |_| "No default WSL distribution found. Install a WSL distribution first.",
            )?;
            registry_string(
                &format!(r"{WSL_REGISTRY}\{default}"),
                w!("DistributionName"),
            )
            .map_err(|_| "Could not read the default WSL distribution name.")?
        }
        (Some(flag), Some(name), None) if flag == "--distro" => name,
        _ => return Err("Usage: wsl-explorer-paths.exe [--distro <distribution>]".into()),
    };
    if !valid_distribution(&name) {
        return Err("Invalid WSL distribution name.".into());
    }
    Ok(name)
}

fn registry_string(key: &str, value: PCWSTR) -> windows::core::Result<String> {
    let key = wide(key);
    let mut buffer = [0u16; 512];
    let mut bytes = size_of::<[u16; 512]>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
        .ok()?;
    }
    let units = (bytes as usize / size_of::<u16>()).saturating_sub(1);
    Ok(String::from_utf16_lossy(&buffer[..units]))
}

fn message_loop() -> Result<(), Box<dyn Error>> {
    let mut message = MSG::default();
    loop {
        match unsafe { GetMessageW(&mut message, None, 0, 0) }.0 {
            -1 => return Err(windows::core::Error::from_thread().into()),
            0 => return Ok(()),
            _ => unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            },
        }
    }
}

unsafe extern "system" fn keyboard_hook(code: i32, message: WPARAM, data: LPARAM) -> LRESULT {
    if code >= 0 && message.0 == WM_KEYDOWN as usize {
        // Windows provides a valid KBDLLHOOKSTRUCT for this hook notification.
        let key = unsafe { &*(data.0 as *const KBDLLHOOKSTRUCT) };
        if key.vkCode == u32::from(VK_RETURN.0)
            && [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
                .iter()
                .all(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } >= 0)
        {
            EXPLORER.with(|state| {
                if let Ok(state) = state.try_borrow()
                    && let Some(explorer) = state.as_ref()
                {
                    explorer.translate_address();
                }
            });
        }
    }

    // Explorer still receives the original Enter key and opens the rewritten address itself.
    unsafe { CallNextHookEx(None, code, message, data) }
}

impl Explorer {
    fn translate_address(&self) {
        let window = unsafe { GetForegroundWindow() };
        if !is_window_class(window, "CabinetWClass") {
            return;
        }
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetGUIThreadInfo(0, &mut info) }.is_err() {
            return;
        }

        if is_window_class(info.hwndFocus, "Edit") {
            self.translate_classic_address(window, info.hwndFocus);
        } else if is_window_class(info.hwndFocus, "InputSiteWindowClass")
            || is_window_class(
                info.hwndFocus,
                "Microsoft.UI.Content.DesktopChildSiteBridge",
            )
        {
            // Providers can disappear as tabs or windows close. Let Enter pass through on error.
            let _ = self.translate_modern_address(window);
        }
    }

    fn translate_modern_address(&self, window: HWND) -> windows::core::Result<()> {
        unsafe {
            let edit = self.automation.GetFocusedElement()?;
            if edit.CurrentClassName()? != "TextBox" || edit.CurrentAutomationId()? != "TextBox" {
                return Ok(());
            }

            let walker = self.automation.RawViewWalker()?;
            let address = walker.GetParentElement(&edit)?;
            if address.CurrentAutomationId()? != "PART_AutoSuggestBox" {
                return Ok(());
            }
            let site = walker.GetParentElement(&address)?;
            if site.CurrentClassName()? != "InputSiteWindowClass" {
                return Ok(());
            }
            let bridge = walker.GetParentElement(&site)?;
            let explorer = walker.GetParentElement(&bridge)?;
            if explorer.CurrentNativeWindowHandle()? != window {
                return Ok(());
            }

            let value: IUIAutomationValuePattern = edit.GetCurrentPatternAs(UIA_ValuePatternId)?;
            let text = value.CurrentValue()?.to_string();
            if let Some(path) = to_windows_path(&text, &self.distribution)
                && GetForegroundWindow() == window
            {
                value.SetValue(&BSTR::from(path))?;
            }
        }
        Ok(())
    }

    fn translate_classic_address(&self, window: HWND, edit: HWND) {
        let mut current = edit;
        while let Ok(parent) = unsafe { GetParent(current) } {
            if parent == window {
                return;
            }
            if is_window_class(parent, "Address Band Root") {
                if let Some(text) = read_edit(edit)
                    && let Some(path) = to_windows_path(&text, &self.distribution)
                    && unsafe { GetForegroundWindow() } == window
                {
                    let path = wide(&path);
                    unsafe {
                        SendMessageTimeoutW(
                            edit,
                            WM_SETTEXT,
                            WPARAM(0),
                            LPARAM(path.as_ptr() as isize),
                            SMTO_ABORTIFHUNG,
                            100,
                            None,
                        );
                    }
                }
                return;
            }
            current = parent;
        }
    }
}

fn read_edit(edit: HWND) -> Option<String> {
    let mut text = vec![0u16; 32_768];
    let mut length = 0;
    let result = unsafe {
        SendMessageTimeoutW(
            edit,
            WM_GETTEXT,
            WPARAM(text.len()),
            LPARAM(text.as_mut_ptr() as isize),
            SMTO_ABORTIFHUNG,
            100,
            Some(&mut length),
        )
    };
    (result.0 != 0 && length < text.len() - 1).then(|| String::from_utf16_lossy(&text[..length]))
}

fn is_window_class(window: HWND, expected: &str) -> bool {
    let mut name = [0u16; 128];
    let length = unsafe { GetClassNameW(window, &mut name) };
    length > 0
        && name[..length as usize]
            .iter()
            .copied()
            .eq(expected.encode_utf16())
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn show_error(message: &str) {
    let message = BSTR::from(message);
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(message.as_ptr()),
            w!("WSL Explorer Paths"),
            MB_ICONERROR,
        );
    }
}

struct Instance(HANDLE);
impl Drop for Instance {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

struct Hook(HHOOK);
impl Drop for Hook {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

struct Com;
impl Com {
    fn initialize() -> windows::core::Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        Ok(Self)
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}
