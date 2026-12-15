//! 装配 NTSC NES 硬件，首期限定标准 NROM 子集。
//!
//! 当前仅声明模块边界。

/// 连接时钟、总线、芯片与卡带，定义 NES 帧边界。
pub mod machine {}

/// 识别首期支持的介质头和尺寸，拒绝未知板型。
pub mod ines {}

/// 预留 NES 处理器变体的指令、周期与中断行为。
pub mod cpu {}

/// 组织内部 RAM 镜像、I/O 端口、DMA 和卡带地址窗口。
pub mod bus {}

/// 预留背景、精灵、扫描时序和状态寄存器行为。
pub mod ppu {}

/// 预留音频计数、采样和相关中断行为。
pub mod apu {}

/// 描述标准单手柄的锁存和串行采样。
pub mod controller {}

/// 管理卡带窗口、镜像和映射器选择。
pub mod cartridge {}

/// 限定标准 NROM-128 与 NROM-256 的映射范围。
pub mod nrom {}
