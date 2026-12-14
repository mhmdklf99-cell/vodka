//! Optional present-window counters. Concurrent completions are charged to
//! their observation window, not necessarily the frame that initiated work.
pub(crate) mod policy;
use std::sync::{
    OnceLock,
    atomic::{AtomicU32, AtomicU64, Ordering::Relaxed},
};
use std::time::Instant;
static OPTIONS: AtomicU32 = AtomicU32::new(0);
pub fn configure(text: &str) -> Result<(), String> {
    OPTIONS.store(policy::parse(text)?, Relaxed);
    if !text.is_empty() {
        tracing::info!("UMA_OPTIONS {text}");
    }
    Ok(())
}
#[inline]
pub(crate) fn on(bit: u32) -> bool {
    OPTIONS.load(Relaxed) & bit != 0
}
#[inline]
pub(crate) fn tracing_on() -> bool {
    on(policy::TRACE)
}

pub(crate) static WORKERS: AtomicU64 = AtomicU64::new(0);
pub(crate) static DEPTH: AtomicU64 = AtomicU64::new(0);
pub(crate) const WORK: usize = 0;
pub(crate) const SLEEP: usize = 1;
pub(crate) const LOCK: usize = 2;
pub(crate) const FENCE: usize = 3;
pub(crate) const SUBMITS: usize = 4;
pub(crate) const HIT: usize = 5;
pub(crate) const MAKE: usize = 6;
pub(crate) const UPLOAD: usize = 7;
pub(crate) const CPU: usize = 8;
pub(crate) const CPU_SAMPLES: usize = 9;
pub(crate) const INLINE: usize = 10;
pub(crate) const PSO_US: usize = 11;
pub(crate) const GPU: usize = 12;
static COUNTERS: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];
static HZ: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
#[inline]
pub(crate) fn add(index: usize, delta: u64) {
    if tracing_on() {
        COUNTERS[index].fetch_add(delta, Relaxed);
    }
}
pub(crate) struct Timer(usize, Option<Instant>);
impl Timer {
    #[inline]
    pub(crate) fn start(index: usize) -> Self {
        Self(index, tracing_on().then(Instant::now))
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        if let Some(start) = self.1 {
            add(self.0, start.elapsed().as_micros() as u64);
        }
    }
}
pub(crate) fn cpu_us() -> Option<u64> {
    if !tracing_on() {
        return None;
    }
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
    let [mut born, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: pseudo-handle of the caller, four writable FILETIMEs.
    let ok = unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut born,
            &mut end,
            &mut kernel,
            &mut user,
        )
    };
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    (ok != 0).then(|| (ticks(kernel) + ticks(user)) / 10)
}

pub(crate) fn frequency(queue: usize, hz: u64) {
    if tracing_on() {
        HZ[queue].store(hz, Relaxed);
    }
}
pub(crate) fn frame(dt: u32, draws: u64, prep: u64, thin: u64, sync: u64, present: u64) {
    static START: OnceLock<Instant> = OnceLock::new();
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Relaxed);
    let us = START.get_or_init(Instant::now).elapsed().as_micros();
    let [
        busy,
        sleep,
        lock,
        fence,
        sends,
        hits,
        made,
        upload,
        cpu,
        samples,
        inline,
        pso,
        gfx,
        compute,
    ] = COUNTERS.each_ref().map(|c| c.swap(0, Relaxed));
    let [gfx_hz, compute_hz] = HZ.each_ref().map(|v| v.load(Relaxed));
    let workers = WORKERS.load(Relaxed);
    let depth = DEPTH.swap(0, Relaxed);
    let token = crate::frame::current();
    let fg = crate::dlssfg::generated_each();
    let xe = u8::from(crate::xefg::presents());
    tracing::info!(
        "UMA_FRAME seq={seq} token={token} t_us={us} dt_us={dt} draws={draws} prep_us={prep} prep_cpu_us={cpu} cpu_samples={samples} thin_us={thin} sync_us={sync} present_us={present} workers={workers} busy_us={busy} inline_us={inline} sleep_us={sleep} ready_peak={depth} lock_us={lock} fence_us={fence} submits={sends} pso_cached={hits} pso_new={made} pso_us={pso} upload_bytes={upload} gfx_ticks={gfx} gfx_hz={gfx_hz} compute_ticks={compute} compute_hz={compute_hz} fg={fg} xefg={xe}"
    );
    if seq.is_multiple_of(30) {
        use crate::hostmem::{Place, now};
        let account = now();
        tracing::info!(
            "UMA_MEMORY seq={seq} t_us={us} card_bytes={} host_bytes={}",
            account.total(Place::Card),
            account.total(Place::Pc)
        );
    }
}
