mod blast;
mod buildings;
mod city;
mod geo;
mod items;
mod landmarks;
mod npc;
mod player;
mod quest;
mod sound;
mod testdrive;
mod ui;
mod world;

use bevy::log::{DEFAULT_FILTER, LogPlugin};
use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(LogPlugin { filter: format!("{DEFAULT_FILTER},bevy_gltf=error,bevy_ecs::hierarchy=error"), ..default() }).set(WindowPlugin {
            primary_window: Some(Window { title: "Reykjavík Nuclear".into(), resolution: (1280, 720).into(), ..default() }),
            ..default()
        }))
        .add_plugins((sound::SoundPlugin, world::WorldPlugin, player::PlayerPlugin, npc::NpcPlugin, ui::UiPlugin, testdrive::TestDrive))
        .run();
}
