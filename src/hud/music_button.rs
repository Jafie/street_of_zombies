//! The button that cuts the music, in the right corner of the black band below the play area. It
//! is there on every screen, title screen included.

use bevy::input::keyboard::Key;
use bevy::prelude::*;

use super::{text_font, ACCENT_COLOR};
use crate::game::{GameAssets, GameSet};
use crate::soundtrack::MusicSwitch;

/// Character typed to cut the music. Matched on what the key types and not on its position, which
/// is not the same on every keyboard layout.
const MUSIC_KEY: &str = "M";

const BUTTON_HEIGHT: f32 = 31.0;
/// Space between the button and the edges of the window
const BUTTON_MARGIN: f32 = 4.0;
const ICON_FONT_SIZE: f32 = 22.0;
const LABEL_FONT_SIZE: f32 = 16.0;
/// Size of the line crossing out the icon when the music is off
const SLASH_SIZE: Vec2 = Vec2::new(28.0, 3.0);

/// Drawn with the symbol font: the main font has no music note
const ICON: &str = "♫";
const BUTTON_BACKGROUND_COLOR: Color = Color::srgb(0.04, 0.04, 0.05);
const MUSIC_ON_COLOR: Color = Color::WHITE;
const MUSIC_OFF_COLOR: Color = Color::srgb(0.4, 0.4, 0.45);
const SLASH_COLOR: Color = Color::srgb(0.92, 0.12, 0.18);
const LABEL_COLOR: Color = Color::WHITE;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn_music_button_system)
        .add_systems(
            Update,
            (
                toggle_music_on_key_system.in_set(GameSet::Input),
                update_music_button_system
                    .in_set(GameSet::Presentation)
                    .run_if(resource_changed::<MusicSwitch>),
            ),
        );
}

/// Marks the music note
#[derive(Component)]
struct MusicIcon;

/// Marks the text telling how to turn the music off or on
#[derive(Component)]
struct MusicLabel;

/// Marks the line crossing out the music note, shown when the music is off
#[derive(Component)]
struct MusicSlash;

fn spawn_music_button_system(mut commands: Commands, assets: Res<GameAssets>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(BUTTON_MARGIN),
                bottom: Val::Px(BUTTON_MARGIN),
                height: Val::Px(BUTTON_HEIGHT),
                padding: UiRect::horizontal(Val::Px(10.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                ..Default::default()
            },
            BackgroundColor(BUTTON_BACKGROUND_COLOR),
            BorderColor::all(ACCENT_COLOR),
            // Over the title screen
            GlobalZIndex(2),
        ))
        // Not a `Button` widget: once focused, it would also react to space, the fire key
        .observe(toggle_music_on_click)
        .with_children(|button| {
            button
                .spawn(Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..Default::default()
                })
                .with_children(|icon| {
                    icon.spawn((
                        MusicIcon,
                        Text::new(ICON),
                        text_font(&assets.symbol_font, ICON_FONT_SIZE),
                        TextColor(MUSIC_ON_COLOR),
                    ));
                    icon.spawn((
                        MusicSlash,
                        Node {
                            position_type: PositionType::Absolute,
                            width: Val::Px(SLASH_SIZE.x),
                            height: Val::Px(SLASH_SIZE.y),
                            ..Default::default()
                        },
                        UiTransform::from_rotation(Rot2::degrees(-45.0)),
                        BackgroundColor(SLASH_COLOR),
                        Visibility::Hidden,
                    ));
                });
            button.spawn((
                MusicLabel,
                Text::new(label_text(true)),
                text_font(&assets.font, LABEL_FONT_SIZE),
                TextColor(LABEL_COLOR),
            ));
        });
}

fn toggle_music_on_click(click: On<PointerClick>, mut music: ResMut<MusicSwitch>) {
    if click.button == PointerButton::Primary {
        music.toggle();
    }
}

fn toggle_music_on_key_system(
    keyboard_input: Res<ButtonInput<Key>>,
    mut music: ResMut<MusicSwitch>,
) {
    if keyboard_input.get_just_pressed().any(is_music_key) {
        music.toggle();
    }
}

fn is_music_key(key: &Key) -> bool {
    matches!(key, Key::Character(character) if character.eq_ignore_ascii_case(MUSIC_KEY))
}

fn update_music_button_system(
    music: Res<MusicSwitch>,
    mut icon_color: Single<&mut TextColor, With<MusicIcon>>,
    mut slash: Single<&mut Visibility, With<MusicSlash>>,
    mut label: Single<&mut Text, With<MusicLabel>>,
) {
    let (color, slash_visibility) = if music.is_on() {
        (MUSIC_ON_COLOR, Visibility::Hidden)
    } else {
        (MUSIC_OFF_COLOR, Visibility::Inherited)
    };
    icon_color.set_if_neq(TextColor(color));
    slash.set_if_neq(slash_visibility);
    label.0 = label_text(music.is_on());
}

fn label_text(is_music_on: bool) -> String {
    let action = if is_music_on { "MUTE" } else { "UNMUTE" };
    format!("PRESS {MUSIC_KEY} TO {action}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_tells_what_the_key_does_test() {
        assert_eq!(label_text(true), "PRESS M TO MUTE");
        assert_eq!(label_text(false), "PRESS M TO UNMUTE");
    }

    #[test]
    fn music_key_in_both_cases_test() {
        assert!(is_music_key(&Key::Character("m".into())));
        assert!(is_music_key(&Key::Character("M".into())));
    }

    #[test]
    fn other_keys_do_not_cut_the_music_test() {
        assert!(!is_music_key(&Key::Character("r".into())));
        assert!(!is_music_key(&Key::Space));
    }
}
