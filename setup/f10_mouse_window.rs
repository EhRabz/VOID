// Reuse the F6 capture implementation on the window thread. Never send menu clicks to the title.
#[cfg(windows)]
static VOID_MENU_MOUSE: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static VOID_PREVIOUS_CAPTURE: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static VOID_MENU_LDOWN: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
static VOID_MENU_RDOWN: AtomicBool = AtomicBool::new(false);
#[cfg(windows)]
fn void_menu_mouse(hwnd:windows_sys::Win32::Foundation::HWND,message:u32,wparam:usize,lparam:isize)->bool {
    use windows_sys::Win32::UI::WindowsAndMessaging as wm;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let open=crate::settings::is_open();
    let down=message==wm::WM_KEYDOWN && wparam==0x79 && (lparam&(1<<30))==0;
    // F10 itself can arrive before the input poll has opened the menu.
    if down && !open && !VOID_MENU_MOUSE.load(Ordering::Relaxed) {
        VOID_PREVIOUS_CAPTURE.store(CAPTURED.load(Ordering::Relaxed),Ordering::Relaxed);
        set_capture(hwnd,false);
    }
    if open {
        if !VOID_MENU_MOUSE.swap(true,Ordering::Relaxed) {
            if CAPTURED.load(Ordering::Relaxed) {VOID_PREVIOUS_CAPTURE.store(true,Ordering::Relaxed);}
            VOID_MENU_LDOWN.store(false,Ordering::Relaxed);VOID_MENU_RDOWN.store(false,Ordering::Relaxed);
            set_capture(hwnd,false);MOUSE_BUTTONS.store(0,Ordering::Relaxed);discard_motion();
        }
        match message {
            wm::WM_KILLFOCUS=>{
                VOID_PREVIOUS_CAPTURE.store(false,Ordering::Relaxed);VOID_MENU_LDOWN.store(false,Ordering::Relaxed);VOID_MENU_RDOWN.store(false,Ordering::Relaxed);
                return false;
            },
            wm::WM_SETCURSOR if (lparam as u16)==wm::HTCLIENT as u16=>{
                unsafe {wm::SetCursor(wm::LoadCursorW(std::ptr::null_mut(),wm::IDC_ARROW));}return true;
            },
            wm::WM_LBUTTONDOWN|wm::WM_LBUTTONDBLCLK=>{VOID_MENU_LDOWN.store(true,Ordering::Relaxed);},
            wm::WM_LBUTTONUP=>{
                if VOID_MENU_LDOWN.swap(false,Ordering::Relaxed) {
                    let mut rect:windows_sys::Win32::Foundation::RECT=unsafe{std::mem::zeroed()};
                    if unsafe{wm::GetClientRect(hwnd,&mut rect)}!=0 {
                        let w=(rect.right-rect.left).max(1) as f32;let h=(rect.bottom-rect.top).max(1) as f32;
                        let x=(lparam as u16 as i16) as f32;let y=((lparam>>16) as u16 as i16) as f32;
                        crate::settings::void_mouse_click(x/w,y/h);
                    }
                }
            },
            wm::WM_RBUTTONDOWN|wm::WM_RBUTTONDBLCLK=>{VOID_MENU_RDOWN.store(true,Ordering::Relaxed);},
            wm::WM_RBUTTONUP=>{if VOID_MENU_RDOWN.swap(false,Ordering::Relaxed){crate::settings::void_mouse_back();}},
            wm::WM_MOUSEWHEEL=>crate::settings::void_mouse_wheel((wparam>>16) as u16 as i16),
            wm::WM_INPUT=>{unsafe{wm::DefWindowProcW(hwnd,message,wparam,lparam);}},
            wm::WM_MOUSEMOVE|wm::WM_MOUSEHWHEEL|wm::WM_MBUTTONDOWN|wm::WM_MBUTTONUP|wm::WM_MBUTTONDBLCLK|wm::WM_XBUTTONDOWN|wm::WM_XBUTTONUP|wm::WM_XBUTTONDBLCLK|wm::WM_KEYDOWN|wm::WM_KEYUP|wm::WM_SYSKEYDOWN|wm::WM_SYSKEYUP|wm::WM_CHAR|wm::WM_SYSCHAR=>{},
            _=>return false,
        }
        return true;
    }
    // After closing, wait for held mouse buttons to come up before restoring capture.
    if VOID_MENU_MOUSE.load(Ordering::Relaxed) {
        if message==wm::WM_KILLFOCUS {VOID_PREVIOUS_CAPTURE.store(false,Ordering::Relaxed);}
        let buttons_down=[1,2,4,5,6].into_iter().any(|vk|unsafe{GetAsyncKeyState(vk)}<0);
        let mouse_message=matches!(message,wm::WM_MOUSEMOVE|wm::WM_LBUTTONDOWN|wm::WM_LBUTTONUP|wm::WM_LBUTTONDBLCLK|wm::WM_RBUTTONDOWN|wm::WM_RBUTTONUP|wm::WM_RBUTTONDBLCLK|wm::WM_MBUTTONDOWN|wm::WM_MBUTTONUP|wm::WM_MBUTTONDBLCLK|wm::WM_XBUTTONDOWN|wm::WM_XBUTTONUP|wm::WM_XBUTTONDBLCLK|wm::WM_MOUSEWHEEL|wm::WM_MOUSEHWHEEL|wm::WM_INPUT);
        if !buttons_down {
            VOID_MENU_MOUSE.store(false,Ordering::Relaxed);VOID_MENU_LDOWN.store(false,Ordering::Relaxed);VOID_MENU_RDOWN.store(false,Ordering::Relaxed);
            MOUSE_BUTTONS.store(0,Ordering::Relaxed);discard_motion();
            if VOID_PREVIOUS_CAPTURE.swap(false,Ordering::Relaxed)&&mnk_enabled()&&unsafe{wm::GetForegroundWindow()==hwnd}&&!crate::mapmouse::is_map_active(){set_capture(hwnd,true);}
        }
        // Consume the release or motion that triggered recapture too.
        if mouse_message {if message==wm::WM_INPUT{unsafe{wm::DefWindowProcW(hwnd,message,wparam,lparam);}}return true;}
    }
    if matches!(message,wm::WM_KEYDOWN|wm::WM_KEYUP) && wparam==0x79 {return true;}
    false
}
