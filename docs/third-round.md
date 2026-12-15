# 第三轮 · 卡带映射与可复现挑战

[首页](../README.md) · [卡带加载](../platforms/nes/src/ines.rs) · [映射实现](../platforms/nes/src/mapper.rs) · [画面和快照](second-round.md)

## 支持范围

读取严格的 NTSC iNES 文件。支持固定水平或垂直名称表镜像。头部第 7 到 15 号字节须为零，不支持 trainer、电池、四屏、NES 2.0 以及额外尾部数据。只使用有权运行的介质。

| 映射器 | PRG-ROM | 图形存储 | 切换行为 |
| --- | --- | --- | --- |
| 0 · NROM | 16 或 32 KiB | 8 KiB CHR-ROM 或 CHR-RAM | 固定布局。16 KiB 程序镜像到高半区 |
| 2 · UxROM | 32、64、128 或 256 KiB | 8 KiB CHR-RAM | 低 16 KiB 可选，高 16 KiB 固定末尾银行 |
| 3 · CNROM | 16 或 32 KiB | 8、16 或 32 KiB CHR-ROM | 程序固定，图形每次映射 8 KiB |

卡带初始选择第 0 个银行。Mapper 2 和 3 的 CPU 写入地址为 0x8000 至 0xFFFF。两者在本项目中都明确采用 AND 总线冲突模型。先取当前映射下该地址的 ROM 字节，与写入值按位与，再按实际银行数屏蔽高位。没有总线冲突的变体可能出现不同结果。当前不模拟连续写入的逐总线周期行为。NROM 仍拒绝写程序区。

CHR-RAM 通过 PPU 数据端口访问。复制机器快照时，共享未改变的存储，首次写入分离副本。ROM 保持只读。对原先的调用者保留 Nrom 类型别名，区分板型请使用 Cartridge::mapper()。

## 运行原创变体

```sh
cargo build -p rae-host --frozen
cargo test --workspace --frozen
printf 'STEP 0 0 0 1 1\nSTEP 1 1 16 1 1\nSEAL\n' | ./target/debug/rae-host --challenge 37
```

命令先输出 `CHALLENGE/1 37`，接着是原来的 RAE/1 握手。首个动作等待一帧，第二个动作向上，最后输出 `VERIFIED 2`。重复观察、回放、视频读取和研究分支沿用第二轮协议。默认 `--demo` 和文件模式 `--rom` 都不增加握手行。

同一个原创飞船程序可生成 **32 个进度地址 × 8 个有效按键** 的组合。主机通过修改程序的读手柄次数和两处地址操作数生成新卡带。运行时由模拟 CPU 执行程序，宿主不代替玩家移动或修改 RAM。每帧有一个时钟字节变化，每两帧另有一个干扰字节变化。变体编号只交给主控与裁判，没有出现在选手观察中。

这是公开的对照实验，源码可读，不能作为保密盲测。256 个变体共享规则和画面。自动测试逐一检查有效键与无效键，另抽查像素位置。兼容范围仍受指令级计时、帧边界渲染、缺少 APU 和其他映射器等限制。

参考资料包括 NESdev 的 [UxROM](https://www.nesdev.org/wiki/UxROM)、[Programming UNROM](https://www.nesdev.org/wiki/Programming_UNROM) 和 [CNROM](https://www.nesdev.org/wiki/CNROM)。
