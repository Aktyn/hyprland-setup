pub(crate) trait PanelBase {
    /// Destroys the platform window
    fn destroy(&self, cx: &mut gpui::App) -> anyhow::Result<()>;
}
