//! Keeping an always-on-top window on top, decided as pure logic.
//!
//! Windows keeps all "topmost" windows in their own band, ordered like any other windows: the one
//! used most recently is highest. Asking for topmost once (what the toolkit does) therefore does not
//! keep the widget visible once another topmost window (a dock, a clipboard tool, a video call
//! overlay) is clicked, and the flag can also be lost (a window-style reset). So the app checks the
//! stack now and then and raises the widget again, but only when something visible and topmost is
//! actually covering part of it, and never fights the taskbar or its own other windows.

/// One window in the stack, front to back, as read from the OS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackEntry {
    pub id: isize,
    pub class: String,
    /// Screen rectangle, `(left, top, right, bottom)`.
    pub rect: (i32, i32, i32, i32),
    pub visible: bool,
    /// Hidden by the desktop manager (another virtual desktop, a suspended app), though "visible".
    pub cloaked: bool,
    pub topmost: bool,
    /// Belongs to this app (the settings window, a toast helper): never worth fighting.
    pub own: bool,
}

/// Windows that must stay above an always-on-top widget: raising over them would fight their
/// owner (Explorer raises the taskbar whenever it is used).
const LEAVE_ALONE: [&str; 2] = ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

fn overlap(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    let (w, h) = (
        a.2.min(b.2) as i64 - a.0.max(b.0) as i64,
        a.3.min(b.3) as i64 - a.1.max(b.1) as i64,
    );
    w > 0 && h > 0
}

/// Should the window `me` be raised to the top of the topmost band? `stack` is front to back.
pub fn needs_raise(stack: &[StackEntry], me: isize) -> bool {
    let Some(at) = stack.iter().position(|e| e.id == me) else {
        return false;
    };
    let mine = &stack[at];
    let (l, t, r, b) = mine.rect;
    if r <= l || b <= t {
        return false; // not laid out yet
    }
    if !mine.topmost {
        return true;
    }
    stack[..at].iter().any(|e| {
        e.topmost
            && e.visible
            && !e.cloaked
            && !e.own
            && !LEAVE_ALONE.contains(&e.class.as_str())
            && overlap(e.rect, mine.rect)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(id: isize, class: &str, rect: (i32, i32, i32, i32)) -> StackEntry {
        StackEntry {
            id,
            class: class.to_owned(),
            rect,
            visible: true,
            cloaked: false,
            topmost: true,
            own: false,
        }
    }

    const ME: isize = 100;
    const WIDGET: (i32, i32, i32, i32) = (1000, 100, 1250, 340);

    fn me() -> StackEntry {
        let mut w = win(ME, "Window Class", WIDGET);
        w.own = true;
        w
    }

    #[test]
    fn nothing_above_the_widget_needs_no_raise() {
        assert!(!needs_raise(&[me(), win(5, "x", WIDGET)], ME));
    }

    #[test]
    fn a_visible_topmost_window_covering_the_widget_raises_it() {
        let dock = win(7, "WinUIDesktopWin32WindowClass", (900, 150, 1100, 400));
        assert!(needs_raise(&[dock, me()], ME));
    }

    #[test]
    fn a_topmost_window_that_does_not_overlap_is_left_alone() {
        let far = win(7, "x", (0, 0, 800, 600));
        assert!(!needs_raise(&[far, me()], ME));
        // Touching edges is not covering.
        let adjacent = win(8, "x", (750, 100, 1000, 340));
        assert!(!needs_raise(&[adjacent, me()], ME));
    }

    #[test]
    fn hidden_cloaked_or_empty_windows_do_not_count() {
        let mut hidden = win(7, "x", WIDGET);
        hidden.visible = false;
        let mut cloaked = win(8, "x", WIDGET);
        cloaked.cloaked = true;
        let empty = win(9, "x", (1100, 200, 1100, 200));
        assert!(!needs_raise(&[hidden, cloaked, empty, me()], ME));
    }

    #[test]
    fn the_taskbar_and_our_own_windows_are_never_fought() {
        let taskbar = win(7, "Shell_TrayWnd", WIDGET);
        let second = win(8, "Shell_SecondaryTrayWnd", WIDGET);
        let mut ours = win(9, "Window Class", WIDGET);
        ours.own = true;
        assert!(!needs_raise(&[taskbar, second, ours, me()], ME));
    }

    #[test]
    fn only_windows_in_front_of_the_widget_matter() {
        let behind = win(7, "x", WIDGET);
        assert!(!needs_raise(&[me(), behind], ME));
    }

    #[test]
    fn a_widget_that_lost_its_topmost_flag_is_raised_even_with_nothing_above() {
        let mut lost = me();
        lost.topmost = false;
        assert!(needs_raise(&[lost], ME));
    }

    #[test]
    fn a_widget_that_is_not_in_the_stack_or_has_no_size_is_left_alone() {
        assert!(!needs_raise(&[win(7, "x", WIDGET)], ME));
        let mut gone = me();
        gone.rect = (0, 0, 0, 0);
        let above = win(7, "x", (0, 0, 2000, 2000));
        assert!(!needs_raise(&[above, gone], ME));
        assert!(!needs_raise(&[], ME));
    }
}
