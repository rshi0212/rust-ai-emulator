# Rust AI Emulator

**给 AI 一台能反复做实验的游戏机。**

*An original Rust emulator for reproducible game experiments, starting with the NES.*

**NROM 写入观测**　仅对固定映射的 NROM，可用 [`Nes::cold_nrom_bus(cart)`](platforms/nes/src/machine.rs) 记录 CPU 对 $8000–$FFFF 的写入尝试，继续执行并保持程序只读。`nrom_writes()` 按顺序返回最近一帧的地址和值。未模拟电气总线冲突及虚写入。此模式拒绝其他映射器，未映射地址和卡带 RAM 保持原有检查。`Nes::cold` 与命令行宿主仍严格报错。

**分屏卷轴取景**　Rust 接口 [`Nes::frame_with_scanlines(p1, p2)`](platforms/nes/src/machine.rs) 在推进双手柄一帧时按可见行采样，返回 256 × 240 个六位调色板索引。适合在一帧内切换远景、赛道与计分栏卷轴的程序。寄存器写入按 CPU 指令近似，未模拟行内变化及 PPU 内部卷轴重载。`video()` 仍返回当前寄存器下的整帧快照。

**临时卡带内存**　Rust 接口 [`rae_nes::ines::load_volatile`](platforms/nes/src/ines.rs) 可单独启用两类带电池标记的 NTSC 卡带。iNES NROM 按 8 KiB 工作内存加载，NES 2.0 MMC1 仅接受子板 0、8 KiB PRG NVRAM 和 CHR ROM。每次加载清零，快照写入独立，退出时不保存。默认 `load` 和命令行宿主沿用原有限制。

**双人实验**　Rust 核心的 `Nes::frame_with_pads(first, second)` 在同一帧接收两只手柄，最低位至最高位依次为 A、B、Select、Start、上、下、左、右。两路共享锁存信号，独立读出。双人回放应全程使用此接口。调用 `frame` 会断开二号手柄。现有宿主协议仍为单手柄。

> **项目阶段 · 第十四轮 · 研究快照与分支试按**
>
> 同一研究进程可以从不可变快照批量试按，自动复用按键历史相同的前缀。正式比赛仍使用独立回放。原创卡带 Weave 把单键、双键、长按和空帧混合在不同长度的动作里，支持顺序变化、阶段回退和失败终点。已测试两份外部 NES 音频诊断程序的手柄、画面、音频和重放。已实现 151 个官方操作码、基础 PPU 图形、单手柄逐帧执行、RAM 与画面读取、重放及研究分支。尚未验证通用商业游戏兼容性。

**[运行快照试按](docs/fourteenth-round.md) · [运行 Weave](docs/thirteenth-round.md) · [运行 Tempo](docs/twelfth-round.md) · [运行 Duet](docs/eleventh-round.md) · [生成 Relay](docs/tenth-round.md) · [逐帧观测](docs/ninth-round.md) · [批量按键和外部测试](docs/eighth-round.md) · [生成 NES 样本](docs/seventh-round.md) · [运行两关实验](docs/sixth-round.md) · [验证延迟输入和 DMC](docs/fifth-round.md) · [运行音画实验](docs/fourth-round.md) · [运行第三轮挑战](docs/third-round.md) · [画面与研究分支](docs/second-round.md) · [首轮逐步实验](docs/first-round.md) · [工作区与依赖图](docs/workspace.md) · [Cargo 清单](Cargo.toml)**

从 [宿主](crates/host/src/lib.rs)、[会话](crates/session/src/lib.rs) 或 [NES 平台](platforms/nes/src/lib.rs) 查看模块声明。在仓库根目录运行 `cargo build --workspace --frozen` 可单独构建本项目。

设想一个实验。先让智能体在原地等待八帧，再从同一起点按住向右八帧。两次实验中，哪些字节都在变？哪些只在移动时变化？把结果与同一时刻的画面对照，智能体就有机会区分计时器和角色坐标。

模拟器负责让这两次实验可以重复，保证观察本身不会改变游戏。哪些字节代表什么，由智能体自己推断。

## 设计取舍

| 目标 | 具体约束 |
| --- | --- |
| 原创实现 | 用 Rust 自行实现硬件行为，不把现有模拟器内核包装成新核心。允许查阅公开硬件资料、使用有授权的测试材料。 |
| 内存优先 | 每个观察点先提供无标注的工作 RAM，再按需提供对齐的画面。运行实例保持只读观察边界。 |
| 可复现 | 锁定核心构建、硬件配置、介质摘要、初态和实际输入，让独立实例重放同一局。 |
| 独立使用 | 可以由本地前端、研究工具或竞技场驱动。核心无需模型、网络、排行榜或游戏专用攻略。 |
| 按硬件扩展 | 平台模块负责连接芯片。先验证一块具体卡带，逐步扩大覆盖面。 |

## 从手柄到观察结果

```mermaid
flowchart TD
    H["外部前端或竞技场"] -->|"已授权的输入与推进请求"| S["会话与时钟"]
    S --> P["平台装配 · 首期 NES"]
    P --> B["总线、CPU、图形、音频、卡带与手柄"]
    B -->|"同一帧边界"| O["只读 RAM 与画面"]
    O --> H
    S --> L["实际输入日志"]
    B --> D["状态摘要与研究快照"]
    L --> V["独立回放验证"]
    D --> V
```

## 第一块试验平台

当前目标为 **NTSC NES、单手柄、映射器 0 至 4 的指定板型**。选择一个可授权使用的测试程序，证明“运行、观察、输入、重放”四件事相互一致，再考虑其他卡带、MD、SNES 和具体街机基板。目前已能执行仓库自带的诊断程序。

配套项目 [Retro AI Arena](https://github.com/rshi0212/retro-ai-arena) 负责接入模型、组织比赛、验证通关与排名。两边只共享版本化的环境协议，各自可以独立发布。

## 设计文档

| 想了解的内容 | 阅读入口 |
| --- | --- |
| 谁能推进硬件，如何保证观察没有副作用 | [架构与时序](docs/architecture.md) |
| 更换卡带、增加平台、拆分芯片时修改哪里 | [模块边界](docs/modules.md) |
| 主控如何请求观察、提交输入和重放 | [环境协议 0.1 草案](docs/protocol.md) |
| 怎样证明核心可复现，哪些情况应拒绝参赛 | [验证计划与路线图](docs/validation.md) |
| 如何参与讨论、提交硬件证据 | [贡献指南](CONTRIBUTING.md) |

## 许可与内容边界

本仓库原创内容使用 [MIT 许可](LICENSE)。不随项目分发商业 ROM、BIOS、游戏素材或第三方模拟器内核。外部测试材料遵循各自的授权条件。
