#![recursion_limit = "256"]
mod blast;
mod buildings;
mod city;
mod details;
mod geo;
mod items;
mod kit;
mod landmarks;
mod notes;
mod npc;
mod player;
mod quest;
mod sound;
mod testdrive;
mod ui;
mod world;

use bevy::asset::AssetMetaCheck;
use bevy::log::{DEFAULT_FILTER, LogPlugin};
use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(AssetPlugin { meta_check: AssetMetaCheck::Never, ..default() }).set(LogPlugin { filter: format!("{DEFAULT_FILTER},bevy_gltf=error,bevy_ecs::hierarchy=error"), ..default() }).set(WindowPlugin {
            primary_window: Some(Window { title: "Reykjavík Nuclear".into(), resolution: (1280, 720).into(), fit_canvas_to_parent: true, ..default() }),
            ..default()
        }))
        .add_plugins((sound::SoundPlugin, world::WorldPlugin, player::PlayerPlugin, npc::NpcPlugin, ui::UiPlugin, testdrive::TestDrive))
        .run();
}
