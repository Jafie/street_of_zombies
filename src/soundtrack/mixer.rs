//! An endless audio source mixing the layers of the soundtrack.
//!
//! The layers are mixed here rather than played by one `AudioPlayer` each, because separate
//! players start a few milliseconds apart and the rhythms would no longer line up.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bevy::audio::{AudioSource, ChannelCount, Decodable, Sample, SampleRate, Source};
use bevy::prelude::*;

/// Time a layer takes to fade in or out, in seconds
const LAYER_FADE_SECS: f32 = 3.0;

/// How many layers are heard, from the first one. Shared with the audio thread: a clone controls
/// the same music.
#[derive(Resource, Debug, Default, Clone)]
pub struct LayersPlaying(Arc<AtomicUsize>);

impl LayersPlaying {
    pub fn set(&self, count: usize) {
        self.0.store(count, Ordering::Relaxed);
    }

    fn get(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

/// A looping piece of music made of layers. They must share the same length, sample rate and
/// number of channels.
#[derive(Asset, TypePath)]
pub struct LayeredMusic {
    layers: Vec<AudioSource>,
    layers_playing: LayersPlaying,
}

impl LayeredMusic {
    pub fn new(layers: Vec<AudioSource>, layers_playing: LayersPlaying) -> Self {
        LayeredMusic {
            layers,
            layers_playing,
        }
    }
}

impl Decodable for LayeredMusic {
    type Decoder = LayerMixer<AudioSource>;

    fn decoder(&self) -> Self::Decoder {
        LayerMixer::new(self.layers.clone(), self.layers_playing.clone())
    }
}

struct Layer<S: Decodable> {
    source: S,
    decoder: S::Decoder,
    gain: f32,
}

/// Decodes every layer in step, silent ones included, and sums them
pub struct LayerMixer<S: Decodable> {
    layers: Vec<Layer<S>>,
    layers_playing: LayersPlaying,
    channels: ChannelCount,
    sample_rate: SampleRate,
    /// Channel of the next sample
    channel: u16,
    /// Change of gain per frame while a layer fades
    fade_step: f32,
}

impl<S: Decodable> LayerMixer<S> {
    /// `sources` must not be empty
    fn new(sources: Vec<S>, layers_playing: LayersPlaying) -> Self {
        let layers: Vec<Layer<S>> = sources
            .into_iter()
            .map(|source| Layer {
                decoder: source.decoder(),
                source,
                gain: 0.0,
            })
            .collect();
        let sample_rate = layers[0].decoder.sample_rate();

        LayerMixer {
            channels: layers[0].decoder.channels(),
            sample_rate,
            layers,
            layers_playing,
            channel: 0,
            fade_step: 1.0 / (LAYER_FADE_SECS * sample_rate.get() as f32),
        }
    }

    /// Move the gain of every layer one frame closer to its target
    fn fade_layers(&mut self) {
        let layers_playing = self.layers_playing.get();
        for (index, layer) in self.layers.iter_mut().enumerate() {
            let step = if index < layers_playing {
                self.fade_step
            } else {
                -self.fade_step
            };
            layer.gain = (layer.gain + step).clamp(0.0, 1.0);
        }
    }

    /// Next sample of the mix, or `None` at the end of the loop
    fn mix(&mut self) -> Option<Sample> {
        self.layers.iter_mut().try_fold(0.0, |sum, layer| {
            Some(sum + layer.decoder.next()? * layer.gain)
        })
    }

    /// Go back to the start of every layer, together so that they stay in step
    fn rewind(&mut self) {
        for layer in &mut self.layers {
            layer.decoder = layer.source.decoder();
        }
        self.channel = 0;
    }
}

impl<S: Decodable> Iterator for LayerMixer<S> {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        if self.channel == 0 {
            self.fade_layers();
        }

        let sample = self.mix().or_else(|| {
            self.rewind();
            self.mix()
        })?;
        self.channel = (self.channel + 1) % self.channels.get();

        Some(sample)
    }
}

impl<S: Decodable> Source for LayerMixer<S> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        self.channels
    }

    fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::SOUNDTRACK_LAYER_PATHS;

    const RATE: u32 = 100;
    const FADE_FRAMES: usize = (LAYER_FADE_SECS * RATE as f32) as usize;

    /// Stereo layer playing fixed samples
    struct TestLayer(Vec<Sample>);

    struct TestDecoder(std::vec::IntoIter<Sample>);

    impl Decodable for TestLayer {
        type Decoder = TestDecoder;

        fn decoder(&self) -> TestDecoder {
            TestDecoder(self.0.clone().into_iter())
        }
    }

    impl Iterator for TestDecoder {
        type Item = Sample;

        fn next(&mut self) -> Option<Sample> {
            self.0.next()
        }
    }

    impl Source for TestDecoder {
        fn current_span_len(&self) -> Option<usize> {
            None
        }

        fn channels(&self) -> ChannelCount {
            ChannelCount::new(2).unwrap()
        }

        fn sample_rate(&self) -> SampleRate {
            SampleRate::new(RATE).unwrap()
        }

        fn total_duration(&self) -> Option<Duration> {
            None
        }
    }

    /// Two layers of two stereo frames, with the control of how many are heard
    fn two_layers() -> (LayerMixer<TestLayer>, LayersPlaying) {
        let layers_playing = LayersPlaying::default();
        let layers = vec![
            TestLayer(vec![0.1, 0.2, 0.3, 0.4]),
            TestLayer(vec![0.01, 0.02, 0.03, 0.04]),
        ];
        (
            LayerMixer::new(layers, layers_playing.clone()),
            layers_playing,
        )
    }

    /// Let every fade finish, stopping at the start of the loop
    fn finish_fades(mixer: &mut LayerMixer<TestLayer>) {
        let frames = FADE_FRAMES + 2 + FADE_FRAMES % 2;
        mixer.take(frames * 2).for_each(drop);
    }

    fn assert_next_samples(mixer: &mut LayerMixer<TestLayer>, expected: &[Sample]) {
        for expected in expected {
            let sample = mixer.next().unwrap();
            assert!(
                (sample - expected).abs() < 1e-4,
                "expected {expected}, got {sample}"
            );
        }
    }

    #[test]
    fn silent_when_no_layer_plays_test() {
        let (mut mixer, _) = two_layers();

        finish_fades(&mut mixer);
        assert_next_samples(&mut mixer, &[0.0; 4]);
    }

    #[test]
    fn only_the_first_layers_are_heard_and_loop_test() {
        let (mut mixer, layers_playing) = two_layers();
        layers_playing.set(1);

        finish_fades(&mut mixer);
        assert_next_samples(&mut mixer, &[0.1, 0.2, 0.3, 0.4, 0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn added_layer_is_mixed_in_step_test() {
        let (mut mixer, layers_playing) = two_layers();
        layers_playing.set(1);
        finish_fades(&mut mixer);

        layers_playing.set(2);
        finish_fades(&mut mixer);
        assert_next_samples(&mut mixer, &[0.11, 0.22, 0.33, 0.44]);
    }

    #[test]
    fn removed_layer_fades_out_test() {
        let (mut mixer, layers_playing) = two_layers();
        layers_playing.set(2);
        finish_fades(&mut mixer);

        layers_playing.set(1);
        finish_fades(&mut mixer);
        assert_next_samples(&mut mixer, &[0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn layer_fades_in_progressively_test() {
        let (mut mixer, layers_playing) = two_layers();
        layers_playing.set(1);

        mixer.by_ref().take(FADE_FRAMES).for_each(drop);
        assert!((mixer.layers[0].gain - 0.5).abs() < 0.01);
        assert_eq!(mixer.layers[1].gain, 0.0);
    }

    /// A layer of another length would cut the others at the end of each loop
    #[test]
    fn soundtrack_files_line_up_test() {
        // One thread per file: decoding is slow in a debug build
        let formats: Vec<_> = SOUNDTRACK_LAYER_PATHS
            .map(|path| {
                std::thread::spawn(move || {
                    let file = format!("{}/assets/{path}", env!("CARGO_MANIFEST_DIR"));
                    let bytes = std::fs::read(file).unwrap().into();
                    let decoder = AudioSource { bytes }.decoder();
                    (decoder.channels(), decoder.sample_rate(), decoder.count())
                })
            })
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect();

        assert!(formats[0].2 > 0);
        assert!(formats.iter().all(|format| *format == formats[0]));
    }
}
