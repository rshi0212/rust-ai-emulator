# 模拟器工作区

[项目首页](../README.md) · [批量按键](eighth-round.md) · [独立 NES 样本](seventh-round.md) · [音频与新板型](fourth-round.md) · [卡带和挑战](third-round.md) · [第二轮能力与限制](second-round.md) · [工作区清单](../Cargo.toml) · [模块设计](modules.md) · [协议](protocol.md)

工作区包含 10 个 Rust 库包。每个包在 `src/lib.rs` 中标出子模块及其职责，便于后续逐个实现。首次阅读可从 [宿主](../crates/host/src/lib.rs) 进入，再看 [会话](../crates/session/src/lib.rs) 和 [NES 平台](../platforms/nes/src/lib.rs)。

## 最重要的依赖方向

下图只展示平台装配相关的编译依赖，箭头从使用方指向依赖项。会话和 NES 是平行的，只有宿主负责选择具体平台。

```mermaid
flowchart TD
    H["rae-host"] --> S["rae-session"]
    H --> N["rae-nes"]
    H --> P["rae-protocol"]
    S --> P
    S --> C["rae-hardware"]
    S --> M["rae-media"]
    S --> T["rae-state"]
    N --> C
    N --> M
    N --> T
    D["rae-diagnostics"] --> C
```

## 包目录

点击包名可打开对应的模块声明与职责说明。表中列出直接依赖，完整关系以各包的 Cargo 清单为准。

| 包 | 职责 | 直接依赖 |
| --- | --- | --- |
| [`rae-protocol`](../crates/protocol/src/lib.rs) | 定义环境协议可见的标识、能力和消息边界 | 无 |
| [`rae-hardware`](../crates/hardware/src/lib.rs) | 描述通用芯片接口、总线事务和硬件时序 | 无 |
| [`rae-media`](../crates/media/src/lib.rs) | 约定介质校验、板型描述和不可变数据的边界 | 无 |
| [`rae-state`](../crates/state/src/lib.rs) | 管理完整机器状态、规范化摘要及快照分支的边界 | 无 |
| [`rae-observation`](../crates/observation/src/lib.rs) | 对已冻结的原始 RAM 和画面提供只读视图 | `rae-protocol` |
| [`rae-replay`](../crates/replay/src/lib.rs) | 定义回放清单、实际输入记录与分歧报告 | `rae-protocol`、`rae-state` |
| [`rae-diagnostics`](../crates/diagnostics/src/lib.rs) | 为开发者预留芯片诊断入口，与比赛宿主分开 | `rae-hardware` |
| [`rae-nes`](../platforms/nes/src/lib.rs) | 装配 NTSC NES 硬件，支持 Mapper 0 至 4 和 7 的受限配置 | `rae-hardware`、`rae-media`、`rae-state` |
| [`rae-session`](../crates/session/src/lib.rs) | 组织平台无关的开局、步进、权限和封存流程 | `rae-hardware`、`rae-media`、`rae-observation`、`rae-protocol`、`rae-replay`、`rae-state` |
| [`rae-host`](../crates/host/src/lib.rs) | 组合选定平台与会话，并隔离宿主传输 | `rae-nes`、`rae-protocol`、`rae-session` |

## 三个拆分决定

- **平台与时钟**。平台定义芯片连线和板型。会话只表达驱动硬件所需的能力，不能依赖 NES。将来增加 MD 时，先在 `platforms/` 添加新包，再由宿主选择它。
- **观察与状态**。观察包仅依赖公开协议。未来由会话传入经授权且已冻结的字节，避免观察器读取总线端口或恢复机器。
- **开发诊断**。诊断包允许依赖硬件定义。宿主和会话的依赖链都不包含诊断包。开发时另行装配诊断工具，正式比赛不应引入追踪入口。

## 改动落点

| 工作 | 首先查看 | 必查边界 |
| --- | --- | --- |
| 加一个 NES 映射器 | [NES 平台](../platforms/nes/src/lib.rs) 中的 [mapper](../platforms/nes/src/mapper.rs) 与 [ines](../platforms/nes/src/ines.rs) | 板型识别、快照、重放 |
| 调整同帧读取方式 | [观察](../crates/observation/src/lib.rs) 和 [会话](../crates/session/src/lib.rs) | 不触发 CPU 读事务，不混用两帧 |
| 变更动作时间语义 | [协议](protocol.md) 和 [回放](../crates/replay/src/lib.rs) | 与竞技场适配器共同核对边界 120 的用例 |

## 构建和查看依赖

在本仓库根目录使用近期稳定版 Rust 和 Cargo 运行下列命令。两个工作区各自带有锁文件，均只依赖仓库内的路径包。构建无需下载第三方 Rust 包、运行模型、加载 ROM 或配置服务密钥。

```sh
cargo tree --workspace --frozen
cargo fmt --all -- --check
cargo build --workspace --frozen
cargo doc --workspace --no-deps --frozen
```

格式检查需要 rustfmt。生成的文档位于本地 `target/doc/` 目录。[首轮运行指南](first-round.md)介绍 rae-host 诊断命令、测试范围和接口限制。未实现的子模块保留设计声明。

## 与竞技场协作

模拟器不依赖竞技场仓库。两边以[环境协议](protocol.md)对齐行为，独立维护各自的数据表示。协议版本与包版本是不同的概念。将来修改可见行为时应更新协议修订、兼容说明和[验证计划](validation.md)。
