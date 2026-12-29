//! TuneUnseal playback engine, DSP chain, spectrum analysis and decoding.
//!
//! The public surface is intentionally split into four modules:
//! - [`engine`]: background playback and the testable synchronous [`EngineCore`]
//! - [`dsp`]: 10-band peaking EQ, loudness levelling/limiter and [`DspSource`]
//! - [`spectrum`]: ring buffer and 32-band FFT analysis
//! - [`decode`]: format mapping and Rodio decoder construction

pub mod decode;
pub mod dsp;
pub mod engine;
pub mod spectrum;

pub use decode::{format_for_path, open_decoder, AudioDecoder, AudioFormat, DecodeError};
pub use dsp::{process_interleaved, process_mono, DspProcessor, DspSource, SharedDsp};
pub use engine::{
    AudioOutput, Engine, EngineCore, EngineSnapshot, FakeOutput, RodioOutput, TICK_INTERVAL,
};
pub use spectrum::{
    band_bin_range, band_edges, band_index_for_frequency, compute_spectrum, SpectrumTap, FFT_SIZE,
    RING_CAPACITY, SPECTRUM_BANDS,
};
