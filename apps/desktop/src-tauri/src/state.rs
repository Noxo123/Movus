#[derive(Default)]
pub struct AppState {
    pub microsoft_account: std::sync::Mutex<Option<movus_auth::MinecraftAccount>>,
}
