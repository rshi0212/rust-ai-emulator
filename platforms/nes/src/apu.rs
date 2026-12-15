//! NTSC five-channel APU. Frame sequencer and PCM share CPU time, including
//! DMA stalls. The mixer is linear and deterministic.
mod dmc;
pub const RATE: u32 = 48000;
const CPU: u32 = 1789773;
const LENGTH: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22,
    192, 24, 72, 26, 16, 28, 32, 30,
];
const NOISE: [u32; 16] = [
    4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Envelope {
    start: bool,
    decay: u8,
    divider: u8,
}
impl Envelope {
    fn tick(&mut self, reg: u8) {
        if self.start {
            self.start = false;
            self.decay = 15;
            self.divider = reg & 15;
        } else if self.divider != 0 {
            self.divider -= 1;
        } else {
            self.divider = reg & 15;
            if self.decay > 0 {
                self.decay -= 1;
            } else if reg & 32 != 0 {
                self.decay = 15;
            }
        }
    }
    fn volume(&self, reg: u8) -> i32 {
        i32::from(if reg & 16 != 0 { reg & 15 } else { self.decay })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Apu {
    dmc: dmc::Dmc,
    regs: [u8; 16],
    enable: u8,
    lengths: [u8; 4],
    env: [Envelope; 4],
    sweep_timer: [u8; 2],
    sweep_reload: [bool; 2],
    phase: [u8; 3],
    ticks: [u32; 4],
    noise: u16,
    linear: u8,
    reload: bool,
    mode: u8,
    sequence: u32,
    pub irq: bool,
    sample_phase: u32,
    pub pcm: Vec<i16>,
}

impl Apu {
    pub fn new() -> Self {
        Self {
            dmc: dmc::Dmc::new(),
            regs: [0; 16],
            enable: 0,
            lengths: [0; 4],
            env: Default::default(),
            sweep_timer: [0; 2],
            sweep_reload: [false; 2],
            phase: [0; 3],
            ticks: [0; 4],
            noise: 1,
            linear: 0,
            reload: false,
            mode: 0,
            sequence: 0,
            irq: false,
            sample_phase: 0,
            pcm: Vec::with_capacity(832),
        }
    }
    pub fn read_status(&mut self) -> u8 {
        let mut status = if std::mem::take(&mut self.irq) { 64 } else { 0 };
        for i in 0..4 {
            if self.lengths[i] != 0 {
                status |= 1 << i;
            }
        }
        status | self.dmc.status()
    }
    pub fn irq_pending(&self) -> bool {
        self.irq || self.dmc.irq
    }
    pub fn write(&mut self, addr: u16, v: u8) {
        match addr {
            0x4010..=0x4013 => self.dmc.write(addr, v),
            0x4015 => {
                self.dmc.write(addr, v);
                self.enable = v & 15;
                for i in 0..4 {
                    if v & (1 << i) == 0 {
                        self.lengths[i] = 0;
                    }
                }
            }
            0x4017 => {
                self.mode = v;
                self.sequence = 0;
                if v & 64 != 0 {
                    self.irq = false;
                }
                if v & 128 != 0 {
                    self.quarter();
                    self.half();
                }
            }
            0x4000..=0x400f => {
                let n = usize::from(addr & 15);
                let i = n / 4;
                self.regs[n] = v;
                if n % 4 == 1 && i < 2 {
                    self.sweep_reload[i] = true;
                }
                if n % 4 == 3 {
                    if self.enable & (1 << i) != 0 {
                        self.lengths[i] = LENGTH[usize::from(v >> 3)];
                    }
                    if i == 2 {
                        self.reload = true;
                    } else {
                        self.env[i].start = true;
                    }
                    if i < 2 {
                        self.phase[i] = 0;
                    }
                }
            }
            _ => {}
        }
    }
    fn period(&self, i: usize) -> u32 {
        u32::from(self.regs[i * 4 + 2]) + (u32::from(self.regs[i * 4 + 3] & 7) << 8)
    }
    fn target(&self, i: usize) -> i32 {
        let p = self.period(i) as i32;
        let r = self.regs[i * 4 + 1];
        let delta = p >> (r & 7);
        if r & 8 == 0 {
            p + delta
        } else {
            p - delta - i32::from(i == 0)
        }
    }
    fn quarter(&mut self) {
        for i in [0, 1, 3] {
            self.env[i].tick(self.regs[i * 4]);
        }
        if self.reload {
            self.linear = self.regs[8] & 127;
        } else {
            self.linear = self.linear.saturating_sub(1);
        }
        if self.regs[8] & 128 == 0 {
            self.reload = false;
        }
    }
    fn half(&mut self) {
        for i in 0..4 {
            let halt = if i == 2 { 128 } else { 32 };
            if self.regs[4 * i] & halt == 0 {
                self.lengths[i] = self.lengths[i].saturating_sub(1);
            }
        }
        for i in 0..2 {
            let r = self.regs[4 * i + 1];
            if self.sweep_timer[i] == 0 && r & 128 != 0 && r & 7 != 0 && self.period(i) >= 8 {
                let t = self.target(i);
                if (0..=2047).contains(&t) {
                    self.regs[4 * i + 2] = t as u8;
                    self.regs[4 * i + 3] = (self.regs[4 * i + 3] & 0xf8) | ((t >> 8) as u8);
                }
            }
            if self.sweep_reload[i] || self.sweep_timer[i] == 0 {
                self.sweep_timer[i] = (r >> 4) & 7;
                self.sweep_reload[i] = false;
            } else {
                self.sweep_timer[i] -= 1;
            }
        }
    }
    fn oscillators(&mut self, cycles: u32) {
        for i in 0..4 {
            if self.lengths[i] == 0 || (i == 2 && self.linear == 0) {
                continue;
            }
            let period = match i {
                0 | 1 => 2 * (self.period(i) + 1),
                2 => self.period(i) + 1,
                _ => NOISE[usize::from(self.regs[14] & 15)],
            };
            self.ticks[i] += cycles;
            if self.ticks[i] < period {
                continue;
            }
            let n = self.ticks[i] / period;
            self.ticks[i] %= period;
            if i == 3 {
                let tap = if self.regs[14] & 128 != 0 { 6 } else { 1 };
                for _ in 0..n {
                    let feedback = (self.noise ^ (self.noise >> tap)) & 1;
                    self.noise = (self.noise >> 1) | (feedback << 14);
                }
            } else {
                self.phase[i] = self.phase[i].wrapping_add(n as u8) & if i == 2 { 31 } else { 7 };
            }
        }
    }
    fn sample(&self) -> i16 {
        let mut mix = 0;
        for i in 0..2 {
            if self.lengths[i] == 0 || self.period(i) < 8 || self.target(i) > 2047 {
                continue;
            }
            let ctrl = self.regs[4 * i];
            let wave = [0x02u8, 0x06, 0x1e, 0xf9][usize::from(ctrl >> 6)];
            let sign = if wave & (1 << self.phase[i]) != 0 {
                1
            } else {
                -1
            };
            mix += sign * self.env[i].volume(ctrl) * 360;
        }
        if self.lengths[2] != 0 && self.linear != 0 && self.period(2) > 1 {
            let p = i32::from(self.phase[2]);
            let v = if p < 16 { 15 - p } else { p - 16 };
            mix += (2 * v - 15) * 480;
        }
        if self.lengths[3] != 0 {
            let sign = if self.noise & 1 == 0 { 1 } else { -1 };
            mix += sign * self.env[3].volume(self.regs[12]) * 240;
        }
        (mix + i32::from(self.dmc.level) * 72) as i16
    }
    #[cfg(test)]
    fn tick(&mut self, cycles: u16) {
        assert_eq!(self.advance(cycles, |_| panic!()), 0);
    }
    pub fn advance(&mut self, cycles: u16, mut read: impl FnMut(u16) -> u8) -> u16 {
        let mut stall = self.dmc.fetch(&mut read);
        let mut left = u32::from(cycles) + u32::from(stall);
        while left != 0 {
            let five = self.mode & 128 != 0;
            let event = match self.sequence {
                0..=7456 => 7457,
                7457..=14912 => 14913,
                14913..=22370 => 22371,
                _ if five => 37281,
                _ => 29829,
            };
            let n = left
                .min(event - self.sequence)
                .min(u32::from(self.dmc.timer))
                .min((CPU - self.sample_phase).div_ceil(RATE));
            if self.enable != 0 {
                self.oscillators(n);
            }
            self.dmc.timer -= n as u16;
            if self.dmc.timer == 0 {
                self.dmc.clock();
                let wait = self.dmc.fetch(&mut read);
                left += u32::from(wait);
                stall += wait;
            }
            self.sequence += n;
            left -= n;
            self.sample_phase += n * RATE;
            if self.sample_phase >= CPU {
                self.sample_phase -= CPU;
                let sample = self.sample();
                self.pcm.push(sample);
            }
            if self.sequence == event {
                self.quarter();
                if event == 14913 || event > 22371 {
                    self.half();
                }
                if event > 22371 {
                    if !five && self.mode & 64 == 0 {
                        self.irq = true;
                    }
                    self.sequence = 0;
                }
            }
        }
        stall
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_dma_advances_time_and_survives_forks() {
        let mut a = Apu::new();
        a.write(0x4010, 0x8f);
        a.write(0x4013, 1);
        a.write(0x4015, 16);
        let first = a.advance(1045, |_| 0xff);
        assert_eq!(first, 8);
        let mut b = a.clone();
        let rest = a.advance(11000, |addr| addr as u8);
        let small: u16 = (0..1100).map(|_| b.advance(10, |addr| addr as u8)).sum();
        assert_eq!(a, b);
        assert_eq!(rest, small);
        assert_eq!(first + rest, 17 * 4);
        assert_eq!(a.pcm.len(), (12045 + 68) * 48000 / 1789773);
        assert!(a.pcm.iter().any(|&x| x > 0));
        assert_eq!(a.read_status(), 128);
        assert_eq!(a.read_status(), 128);
        assert!(a.irq_pending());
        a.write(0x4015, 0);
        assert!(!a.irq_pending());
    }
    #[test]
    fn every_channel_oscillates_and_disable_silences() {
        for i in 0..4u16 {
            let mut a = Apu::new();
            a.write(0x4015, 1 << i);
            a.write(0x4000 + i * 4, 0xbf);
            a.write(0x4002 + i * 4, 62);
            a.write(0x4003 + i * 4, 0x08);
            a.tick(28000);
            assert_eq!(a.read_status(), 1 << i);
            assert!(
                a.pcm.iter().any(|x| *x < 0) && a.pcm.iter().any(|x| *x > 0),
                "channel {i}"
            );
            a.write(0x4015, 0);
            a.pcm.clear();
            a.tick(300);
            assert!(a.pcm.iter().all(|x| *x == 0));
        }
    }
    #[test]
    fn length_frame_irq_and_sample_phase() {
        let mut a = Apu::new();
        a.write(0x4015, 1);
        a.write(0x4003, 3 << 3);
        a.tick(29829);
        assert_eq!(a.read_status(), 64);
        assert_eq!(a.read_status(), 0);
        a.write(0x4017, 0xc0);
        a.tick(37281);
        assert_eq!(a.read_status(), 0);
        assert_eq!(a.pcm.len(), (29829u64 + 37281) as usize * 48000 / 1789773);
    }
    #[test]
    fn sample_stream_is_independent_of_tick_chunking() {
        let mut a = Apu::new();
        a.write(0x4015, 9);
        a.write(0x4000, 0x82);
        a.write(0x4002, 100);
        a.write(0x4003, 8);
        a.write(0x400c, 0x1a);
        a.write(0x400e, 2);
        a.write(0x400f, 8);
        let mut b = a.clone();
        a.tick(42000);
        for _ in 0..7000 {
            b.tick(6);
        }
        assert_eq!(a, b);
    }
}
