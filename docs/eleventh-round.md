# 第十一轮 · Duet 组合键与延迟反馈

[首页](../README.md) · [卡带生成器](../platforms/nes/src/field/duet.rs) · [画面](../platforms/nes/src/field/art.rs) · [竞技场实验](https://github.com/rshi0212/retro-ai-arena/blob/main/docs/eleventh-round.md)

这是一份原创的单手柄 NES 研究样本。每个阶段都需要同一帧按下两个键。单独测试每个键都不会点亮灯。每次有效输入后要过 2 至 4 帧才能看到灯光和工作 RAM 同时变化。计时过程中不接收新的组合。完成三次推进后出现终点标记。

## 生成与复核

```sh
cargo build --release -p rae-host --frozen
host=target/release/rae-host
dir=$(mktemp -d)
for id in 37 47 101 202; do
    "$host" --make-rom duet "$id" "$dir/duet-$id.nes"
done
sha256sum "$dir"/*.nes
```

也可在本仓库通过测试的 push 工作流中下载 `Rust-AI-Emulator-Duet`。包中仅包含四份原创文件、校验值和 MIT 许可证。文件不进入源码树。下载后解压并执行 `sha256sum -c SHA256SUMS`。

## 对照设计

| 编号 | 用途 | SHA-256 |
| --- | --- | --- |
| 37 | 发现同时按键的效果 | `516649e49e594f74a001f9f4956c148d6567d3cdd600fdf4bef734eb2859a4bd` |
| 101 | 双键组合相同，工作 RAM 地址和延迟顺序改变 | `a96635d4d36cf7661bbd79ae3ef1c69fb4b072a4bb69515312380c5407329203` |
| 47 | 有效双键组合与 37 完全不同 | `51ad7290b40ce5896e8cd7e18f5ac238abb9342d05af69f4f2dac512d7f4ef0e` |
| 202 | 除通过外另有一个不再响应的状态 | `47229a242abc0a0e2f1a35ac04a3b35cc6bed2362e54aa2141d40f5ca1fbc1fd` |

通用输入校验沿用 RAE/1。八个单键可组成 28 个二键组合，排除上下、左右同时按下后还剩 26 个。按键回显在松开后消失。卡带内部用 X 寄存器计时，用 Y 维护阶段，手柄由程序读取完整八位。地址、阶段规则和结束条件不经接口传给参赛控制器。

生成器支持编号 0 到 255。单元测试检查所有参数的组合合法性和若干样本的实际执行。系列参数共享同一套规则，仅用于受控对照。旧样本的生成摘要继续由持续集成核对。这里没有验证实机、其他模拟器或商业卡带兼容性。
