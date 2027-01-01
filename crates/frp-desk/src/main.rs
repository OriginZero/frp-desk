#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod i18n;
mod icon;
mod theme;
mod views;

use cpui::Options;
use cpui_desktop::{Acquired, SingleInstance};

use crate::app::FrpDeskApp;
use crate::icon::{IconBadge, app_icon};
use crate::theme::{appearance_from_mode, build_themes};

pub const APP_ID: &str = "io.frpdesk.app";

fn main() -> Result<(), cpui::Error> {
    let single = match SingleInstance::acquire(APP_ID) {
        Ok(Acquired::Held(instance)) => Some(instance),
        Ok(Acquired::Forwarded) => return Ok(()),
        Err(err) => {
            eprintln!("SingleInstance 不可用，继续运行: {err}");
            None
        }
    };

    let app = FrpDeskApp::new(single);
    let (light, dark) = build_themes(app.config.accent);
    let appearance = appearance_from_mode(app.config.theme_mode);
    let locale = i18n::cpui_locale(app.lang());

    let options = Options::new("FRPDesk")
        .app_id(APP_ID)
        .size(1120, 740)
        .min_size(640, 500)
        .centered()
        .integrated_title_bar(true)
        .icon(app_icon(IconBadge::Idle))
        .appearance(appearance)
        .locale(locale)
        .themes(light, dark);

    cpui::run_in_background(options, app)
}
