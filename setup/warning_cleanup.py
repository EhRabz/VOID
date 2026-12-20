"""Remove retired VOID/upstream release code, not warning suppression.

All cuts are bounded by unique source anchors. The caller first verifies the
pinned upstream Git blob and applies the existing VOID feature patches.
"""

def replace(s, old, new=""):
    if s.count(old) != 1:
        raise RuntimeError("Unexpected cleanup anchor: " + old[:120])
    return s.replace(old, new, 1)

def cut(s, first, following):
    if s.count(first) != 1:
        raise RuntimeError("Unexpected cleanup start: " + first[:120])
    a=s.index(first)
    b=s.find(following,a+len(first))
    if b < 0:
        raise RuntimeError("Missing cleanup end anchor " + repr(following) + " after " + repr(first))
    return s[:a]+s[b:]

def look(s):
    s=replace(s,"use larp_game::settings::{Page, When};\n","")
    s=replace(s,"use crate::modules::gameinput::mouse;\n","")
    s=cut(s,"/// The tested options' places:","/// The tabs with the options there are,")
    s=cut(s,"    Opt(usize),","}\n\nstruct Section")
    s=cut(s,"fn upper(text: &str, chinese: bool)","/// The sizes of the new look's text:")
    s=cut(s,"fn heap_name(mb: Option<u32>)","fn view(s:&State)->View {")
    s=cut(s,"fn opt_of<'a>","/// Shows the menu as it stands in the new look,")
    # The old layout tests only exercised the deleted upstream table.
    s=cut(s,"    #[test]\n    fn untested_tabs()","    fn sample(ask_reset: bool)")
    # Theme patch changes the color literal; remove by its declaration.
    s=cut(s,"const LILAC: Rgb =","const INK: Rgb =")
    return s

def menu(s):
    s=replace(s,"use super::{Pick, QUEUED, State, file, save, share, state};","use super::{Pick, QUEUED, State, save, share, state};")
    s=replace(s,"pub(super) fn classic(s: &State)","pub(super) fn classic(_s: &State)")
    s=cut(s,"fn control_edit_choice_text(","fn apply_control_edit(")
    s=cut(s,"/// Changes keyboard driving from either menu style.","fn act_on_controls(")
    s=cut(s,"pub(super) fn setting_label(","/// The menu as it stands,")
    return s

def settings(s):
    s=cut(s,"    /// Display text for the F10 overlay menu","    /// A number as its choice's text")
    s=cut(s,"fn display_choice(","pub use extra::{set_by_menu, shader_heap_is};")
    return s

def mouse(s):
    s=cut(s,"pub(crate) fn controls_path()","pub(crate) fn set_capturing_rebind(")
    s=replace(s,"    pub(crate) about: &'static str,\n")
    import re
    s,n=re.subn(r'^        about: "[^\n]*",\n', '', s, flags=re.M)
    if n != 40:
        raise RuntimeError(f"Expected 40 retired control descriptions, found {n}")
    return s

def extra(s):
    s=cut(s,"pub(super) fn start(key:","/// A value's name as shown.")
    s=cut(s,"const PERFORMANCE_SETTINGS:","const PERFORMANCE_BACKUP_MARKER:")
    s=cut(s,"fn performance_backup_key(","pub(super) fn performance_backup_available(")
    s=cut(s,"/// Apply only the two graphics options","// ------------------------------------------------------------ shader heap")
    s=cut(s,"pub(super) fn heap()","#[cfg(test)]")
    s=cut(s,"    #[test]\n    fn performance_preset_only_uses_known_picture_settings()","    /// Alt+Enter keeps the mode")
    return s

def file(s):
    return cut(s,"/// Localised version of ","/// The file as it is written when there is none:")

def pipeline(s):
    s=cut(s,"/// How many workers make pipelines while the title is held at its menu","/// Whether any pipeline compiler worker")
    s=cut(s,"/// Whether worker \x60index\x60 leaves:","/// The pipeline workers' stack size")
    s=cut(s,"    #[test]\n    fn hold_workers_match_default_workers_and_leaves_still_works()","    #[test]\n    fn a_preload_run_leaves")
    s=s.replace("(\x60hold_workers_for\x60)", "the configured maximum")
    s=s.replace("([\x60hold_workers_for\x60])", "(VOID memory-aware worker limit)")
    return s

def view_guard(s):
    s=replace(s,"use std::sync::Mutex;\n","")
    s=cut(s,"/// The 5 s line's window, on the flip's thread.","fn tsc()")
    s=cut(s,"/// At every flip (the update thread):","/// Places the guard by default")
    return s
