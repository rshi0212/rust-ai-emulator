# 第十轮 · Relay 的两种接线

[首页](../README.md) · [程序生成器](../platforms/nes/src/field.rs) · [图形](../platforms/nes/src/field/art.rs) · [竞技场实验](https://github.com/rshi0212/retro-ai-arena/blob/main/docs/tenth-round.md)

Relay 是一款原创的单手柄 NES 测试程序。运行时只需普通 iNES 文件。按键、状态切换和绘制由卡带中的 6502 程序完成。宿主不替玩家推进游戏，不向控制器传送状态名称、按键表或获胜信号。

## 生成并观察

```sh
cargo build --release --frozen -p rae-host
host=target/release/rae-host
dir=$(mktemp -d)
for id in 37 165; do
    "$host" --make-rom relay "$id" "$dir/relay-$id.nes"
done
sha256sum "$dir"/*.nes
printf 'ROUTE 0 0 0100\nEVENTS\nSEAL\n' | "$host" --rom "$dir/relay-37.nes"
```

编号范围为 0 到 255，已有文件不会被覆盖。通过 RAM 与画面做无提示实验时，只把生成文件交给受信的运行器。下方规则和源码适合在实验结束后核查。

## 如何区分短暂变化和有效进度

每次从相同的手柄历史重新启动。一组等待两帧，另一组按一个键一帧再松开一帧。计数器在两组同时变化。按键回显只在按下时出现，持久状态在松开后仍可能不同。持久值通过奇数乘法映射，数值变大或变小不能直接说明进展。成功推进两次才点亮一盏灯。三个灯全亮后出现完成图标。错误触发会锁住本局，须重新启动。通关和锁住都可能不再响应手柄。

| 文件 | 每阶段可推进的单键 | 触发锁定的单键 | 无效单键 | SHA-256 |
| --- | ---: | ---: | ---: | --- |
| relay-37.nes | 1 | 3 | 4 | `b226e493abff8e2b6d10e7116dcb2ebf88a14687e2dc22f46c30a4cce7c6db74` |
| relay-165.nes | 3 | 1 | 4 | `77d512dc902fa45080a6df60e54103d6801d637ecd4e4327973d326d7af6b21b` |

两份文件共用六阶段结构。两组相反的分布可以检验优先追踪少见结果的策略。生成器的单元测试遍历 256 种参数的转移规则，另选 4 种参数在 NES 核心上执行，核对隐藏进度、回显、释放和终点画面。持续集成还锁定了新旧四份样本的文件摘要。参数变体属于同一个程序家族，无法代表其他 NES 游戏。
