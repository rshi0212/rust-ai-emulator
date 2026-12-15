# 第四轮 · 可观察的图形、声音与卡带状态

[首页](../README.md) · [卡带加载器](../platforms/nes/src/ines.rs) · [图形核心](../platforms/nes/src/ppu.rs) · [音频核心](../platforms/nes/src/apu.rs) · [实验程序](../platforms/nes/src/lab.rs)

## 运行一次音画实验

使用稳定版 Rust，在仓库根目录运行。素材和程序在本地生成，无需另行获取 ROM。

```sh
cargo build -p rae-host --frozen
cargo test --workspace --frozen
printf 'STEP 0 0 16 1 1\nOBS\nVIDEO\nAUDIO\nSEAL\n' |
  ./target/debug/rae-host --lab 37 | cut -c1-72
```

`--lab ID` 接受 0 到 255。第一行返回 `LAB/1 ID`，下一行是原来的逐步或研究握手。原有的 `--demo`、`--challenge` 和 `--rom` 均保留。上面用 cut 只打印每行前 72 个字符，实际客户端必须读取整行。

实验程序通过 6502 指令读手柄、写 RAM、更新飞船和三组图标，并写入脉冲声道寄存器。爱心、菱形和旗帜分别表示生命、得分和阶段。每个图标旁的横条宽度表示数值。实验中生命按固定时间下降，得分和关卡随有效操作增加，飞船到旗帜后保持位置。五个观察量的 RAM 地址随样本改变。此程序专为校验跨帧观测而设计，测试与竞技场都使用公开源码。

## 音频协议

在普通会话和研究会话中，`AUDIO` 读取最后一个已完成帧。尚未执行一帧时返回 `ERR NoFrame`。之后返回以下单行，字段之间以空格分隔。

```text
AUDIO <boundary> 48000 <count> <pcm>
```

每个样本为一个 16 位有符号单声道值，按补码写成 4 个十六进制字符，最高位先写。样本数由 CPU 时钟和采样相位决定，不能假设每帧恰好 800 个样本。连续读取不推进游戏，恢复快照会恢复振荡器、采样相位和帧缓存。多帧 STEP 只保留末帧音频，需要完整音轨时请逐帧采集。

已实现两路脉冲、一路三角波和一路噪声，包含长度、包络、扫频、线性计数器、帧中断和 DMA 等待期间的推进。当前采用整数线性混音、指令级写入和近似帧时序。没有 DMC 采样、模拟滤波器、精确逐周期写入及音频设备播放。

## 新增卡带配置

继续采用[第三轮的严格 NTSC iNES 头部约束](third-round.md)。PRG 和 CHR 大小仅接受下表区间内的二次幂。8 KiB 工作 RAM 为当前会话的易失存储，未支持电池存档。

| 板型 | 程序和图形存储 | 实现与边界 |
| --- | --- | --- |
| [Mapper 1](../platforms/nes/src/mapper/mmc1.rs) | 32 至 256 KiB PRG，8 至 128 KiB CHR-ROM 或 8 KiB CHR-RAM | 五次串行写入、移位复位、16/32 KiB PRG、4/8 KiB CHR、四种镜像及 RAM 禁用。未实现扩展板布线与连续周期写入抑制 |
| [Mapper 4](../platforms/nes/src/mapper/mmc3.rs) | 32 至 512 KiB PRG，8 至 256 KiB CHR-ROM 或 8 KiB CHR-RAM | 8 KiB PRG 切换、1/2 KiB CHR 切换、窗口反转、镜像、RAM 保护、IRQ 重载与确认。仅模拟指定的 MMC3B 配置 |

MMC3 的 IRQ 使用扫描线近似。当渲染开启、8×8 精灵与背景使用相反的图案表时，在可见行和预渲染行推进计数器。未实现对 PPU A12 总线边沿的逐点滤波，8×16 精灵与分屏效果仍受限。验证包括自制 ROM 实际触发 CPU 中断、映射窗口反转、快照隔离和图形 RAM 别名，不能由此推断商业游戏兼容率。

硬件资料可参考 NESdev 的 [MMC1](https://www.nesdev.org/wiki/MMC1)、[MMC3](https://www.nesdev.org/wiki/MMC3)、[APU](https://www.nesdev.org/wiki/APU)、[声音寄存器](https://www.nesdev.org/wiki/APU_registers) 与[长度计数器](https://www.nesdev.org/wiki/APU_Length_Counter)。
