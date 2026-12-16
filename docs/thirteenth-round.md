# 第十三轮 · Weave

[首页](../README.md) · [卡带生成器及测试](../platforms/nes/src/field/weave.rs) · [竞技场](https://github.com/rshi0212/retro-ai-arena/blob/main/docs/thirteenth-round.md)

## 运行

```sh
cargo build --release --frozen -p rae-host
out=$(mktemp -d)
for id in 37 47 101 202; do
  target/release/rae-host --make-rom weave "$id" "$out/weave-$id.nes"
done
(cd "$out" && sha256sum *.nes)
cargo test --workspace --frozen
```

也可下载通过验证的 push 工作流中的 `Rust-AI-Emulator-Weave`，解压后执行 `sha256sum -c SHA256SUMS`。包内只有四份原创 NROM、校验清单与授权文件。

## 实验问题

只知道手柄布局时，控制器能不能发现若干帧组成的动作，判断失误会回到哪里，并在动作顺序改变时重新组合它们？

每帧读取完整八位手柄，允许连续单键、同时按两键、保持、全松开和直接换键。卡带中的 6502 程序比较当前输入与动作序列。匹配时推进一帧，失误则回到本段起点。每完成一段点亮一盏灯，全部点亮后出现通关标记。有些变体还设置了不能继续操作的失败状态。

| 参数 | 用途 |
| --- | --- |
| 37 | 采集可复用动作 |
| 101 | 三段动作重新排列，反馈字节的位置和编码也变化 |
| 47 | 更换动作，并改变部分长度 |
| 202 | 通关和失败都会停止响应，检查控制器能否保留不确定性 |

## 实现边界

所有动作判断在卡带内完成，不增加模拟器命令。X 指向当前输入位置，Y 保存已完成段数或失败状态。RAM 同时包含时钟、手柄回显、以奇数乘法置换的进度和灯数。普通观察接口不解释这些字节。改变参数会影响程序或布局，游戏规则仍来自同一生成器。测试在本项目的 NES 实现上进行，未认证实体机时序或商用游戏兼容性。

`cargo test` 检查 256 组参数的按键合法性、正常输入与失败键互斥，以及重排关系。另选六组运行实际程序，逐步验证错误输入回退和胜利稳定性，单测覆盖失败后继续按键。旧版样本继续检查原有 SHA-256。
