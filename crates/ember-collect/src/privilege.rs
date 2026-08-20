use windows::Win32::UI::Shell::IsUserAnAdmin;

pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}
