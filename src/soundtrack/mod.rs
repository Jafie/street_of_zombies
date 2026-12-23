//! The soundtrack: layers of the same piece of music stacked as the difficulty rises.

mod mixer;

use bevy::audio::{AddAudioSource, AudioSource, Volume};
use bevy::prelude::*;

use crate::game::{GameAssets, GameSet, GameState};
use crate::progression::Difficulty;
use mixer::{LayeredMusic, LayersPlaying};

const SOUNDTRACK_VOLUME: Volume = Volume::Linear(0.7);
/// Outside a game, only the calmest layer plays
const LAYERS_OUTSIDE_A_GAME: usize = 1;

pub fn plugin(app: &mut App) {
    app.add_audio_source::<LayeredMusic>()
        .init_resource::<LayersPlaying>()
        .init_resource::<MusicSwitch>()
        .add_systems(
            Update,
            (
                start_soundtrack_system
                    .run_if(not(any_with_component::<AudioPlayer<LayeredMusic>>)),
                update_tension_system,
                apply_music_switch_system,
            )
                .in_set(GameSet::Presentation),
        );
}

/// Whether the player wants music. Kept from one game to the next.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicSwitch {
    is_on: bool,
}

impl Default for MusicSwitch {
    fn default() -> Self {
        MusicSwitch { is_on: true }
    }
}

impl MusicSwitch {
    pub fn is_on(&self) -> bool {
        self.is_on
    }

    pub fn toggle(&mut self) {
        self.is_on = !self.is_on;
    }
}

/// Number of layers to play: one more per difficulty level
fn layers_for(state: GameState, difficulty_level: u32) -> usize {
    match state {
        GameState::Playing => difficulty_level as usize + 1,
        GameState::Title | GameState::GameOver => LAYERS_OUTSIDE_A_GAME,
    }
}

/// Start the music, for the whole run, once every layer is loaded
fn start_soundtrack_system(
    mut commands: Commands,
    assets: Res<GameAssets>,
    audio_sources: Res<Assets<AudioSource>>,
    layers_playing: Res<LayersPlaying>,
    mut music: ResMut<Assets<LayeredMusic>>,
) {
    let layers: Option<Vec<AudioSource>> = assets
        .soundtrack_layers
        .iter()
        .map(|layer| audio_sources.get(layer).cloned())
        .collect();

    if let Some(layers) = layers {
        commands.spawn((
            AudioPlayer(music.add(LayeredMusic::new(layers, layers_playing.clone()))),
            // `LayeredMusic` loops by itself
            PlaybackSettings::ONCE.with_volume(SOUNDTRACK_VOLUME),
        ));
    }
}

fn update_tension_system(
    state: Res<State<GameState>>,
    difficulty: Res<Difficulty>,
    layers_playing: Res<LayersPlaying>,
) {
    layers_playing.set(layers_for(*state.get(), difficulty.level()));
}

/// Pause or resume the music. Checked every frame rather than on change, because the switch can be
/// used before the music is loaded.
fn apply_music_switch_system(
    music: Res<MusicSwitch>,
    sinks: Query<&AudioSink, With<AudioPlayer<LayeredMusic>>>,
) {
    for sink in &sinks {
        if sink.is_paused() == music.is_on() {
            sink.toggle_playback();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::SOUNDTRACK_LAYER_PATHS;
    use crate::progression::MAX_DIFFICULTY_LEVEL;

    #[test]
    fn music_switch_test() {
        let mut music = MusicSwitch::default();
        assert!(music.is_on());

        music.toggle();
        assert!(!music.is_on());

        music.toggle();
        assert!(music.is_on());
    }

    #[test]
    fn each_level_adds_a_layer_test() {
        for level in 0..MAX_DIFFICULTY_LEVEL {
            assert_eq!(
                layers_for(GameState::Playing, level + 1),
                layers_for(GameState::Playing, level) + 1
            );
        }
    }

    #[test]
    fn max_level_plays_every_layer_test() {
        assert_eq!(
            layers_for(GameState::Playing, MAX_DIFFICULTY_LEVEL),
            SOUNDTRACK_LAYER_PATHS.len()
        );
    }

    #[test]
    fn music_is_calm_outside_a_game_test() {
        assert_eq!(layers_for(GameState::Title, 0), 1);
        assert_eq!(layers_for(GameState::GameOver, MAX_DIFFICULTY_LEVEL), 1);
    }
}
