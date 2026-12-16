# BurnCloud next

本仓库是 BurnCloud 的整体框架，只放契约签名，是模块之间的函数地图：只规定每块积木的接口（参数进、结果出），不放实现。业务实现按领域放在单独仓库。

## 本地契约图

`crates/` 有 13 个领域，依赖边界测试逐项检查 23 条单向依赖。各包的 `src/` 只包含 lib、model、ports、events 和 errors 五类源码。没有第三方依赖。

- `kernel` 规定标识、时间、货币、事件和资源归属。`identity`、`billing`、`supply` 规定主体和权限、钱包和价格、供应和目录。
- `router` 规定协议适配、路由和尝试观测。`runtime` 规定网关、迁移、任务、恢复和诊断。
- `commerce` 规定合同、采购及核账。`compute`、`inference`、`network` 规定资源、部署、连接与任务归属。
- `trust`、`operations`、`interfaces` 规定验证和审计、运维、客户及运营入口。

在此目录运行 `cargo test --locked --offline --workspace`。各领域的签名和拒绝用例放在相应 crate 的 `tests/` 目录。这些声明只描述接口边界。其他仓库的固定依赖、已发行版本和运行程序不跟随本地声明自动变更。

套餐、订阅、支付、站点互联与缓存亲和、Ratzilla 网页及独立桌面应用只规定技术边界。缺少已批准策略或入口能力时保持关闭。真实服务的凭据、上游协议和计费须另行核实。

`.github/workflows/ci.yml` 调用 [burncloud/ci](https://github.com/burncloud/ci) 的共享工作流，用来在另一个仓库里跑出真实的检查名。

调用方 `uses` 用 `@latest`。共享工作流合入 `main` 并通过该提交的检查后，由发布方把 `latest` 移到该提交。也可以钉 40 位完整 SHA，或不可移动的 `vX.Y.Z`。其他浮动名（`v1`、`main` 等）仍然禁止。

## 本地验证公共事件

`kernel::events::ChannelAttemptFailed` 只表示一次已登记候选渠道的失败。Router 与 Runtime 重导出同一类型。运行时已有的 `ChannelFailed`、`ChannelFailure` 和 `Report::channel_failed` 保持原样。上报方可从详细事件 `detail` 借用两个标识，供路由侧同步观察。

```rust
let observed: router::events::ChannelAttemptFailed<'_> = runtime::events::ChannelAttemptFailed::new(
    &detail.request,
    &detail.channel,
    detail.at,
);
```

同一请求可有多个候选渠道失败。请求号、渠道和 UTC 毫秒时间可用于关联，不能保证投递唯一。需要失败分类时读取原事件。借用的有效期受原标识限制，持久化由业务实现负责。

在本仓库根运行以下命令，分别验证关联字段、跨领域类型兼容和依赖方向。

```bash
cargo test --offline --locked -p kernel --test events
cargo test --offline --locked -p runtime --test signatures router_and_runtime_share_the_kernel_channel_failure_contract
cargo test --offline --locked -p kernel --test dependency_direction
```

以上用例在同一份 Next 源码内运行。锁定旧 Git 修订的业务仓库需统一更新依赖并显式构造公共事件，才会使用新增契约。契约测试不验证日志写入、跨进程投递或告警送达。

## 0.11 迁移

`kernel`、`billing`、`identity`、`supply` 的公开记录和枚举允许后续扩展。此变更不兼容原有的结构体字面量和枚举穷举写法。0.10 使用方继续锁定原提交。升级时统一更换契约版本，不能混用不同来源的同名类型。

- 在定义库外用 `AccountId::new(value)` 和 `Money::new(currency, minor_units)` 构造值。参数顺序与字段声明一致，分组参数以方法文档为准。
- 需要更新一项时，复制或克隆已有记录，再给目标字段赋值。结构体模式保留 `..`。
- 匹配枚举时显式处理现有分支。遇到未知值应停止当前决策并保留原始证据。

### 离线核对多个契约版本

同一套交付物中的独立工作区可以锁定不同提交。1869199 的 Billing 和 Router 使用 Next 0.10.0（`3a45b1a74590bccaa29e7acca6f77ebc847d5862`），Console 的 reports 功能使用 0.11.0（`670925b754d38b533dfe91b9ad09efd833c050bd`）。这些提交用于重现当时的源码，不能据此判断主分支的发布状态。

准备离线目录时，从每个使用方的 `Cargo.lock` 读取完整的 Git 来源和提交号。按仓库和提交分别保存目录源及校验文件。仅按仓库名称合并会让其中一个工作区找不到它指定的版本。准备好离线源后，分别在使用方根目录执行以下命令。

```bash
cargo metadata --locked --offline --all-features --format-version 1
```

核对输出中 Next 各包的 `source`、`version` 和 `manifest_path`。同一个 Next 工作区内的所有契约包必须使用同一版本，内部路径依赖须精确指定该版本。运行 `cargo test --locked --offline -p kernel --test dependency_direction` 检查本工作区的约束。此测试不会读取其他仓库的锁文件。

## 业务仓库

业务代码不写在本仓库。新的业务仓库按领域单独创建，例如 burncloud/billing，用 git tag 或 40 位 rev 依赖这里的契约。

1. 业务仓库自己的第一笔提交包含 `.github/`、`rust-toolchain.toml` 和 `Cargo.toml` 的 `[lints]`。不要靠之后的 pull request 补这些路径。
2. 保持 `edition`、`rust-version`、`[lints.rust] unsafe_code = "forbid"`，并提交 `Cargo.lock`。
3. 本仓库不引入第三方依赖。业务仓库若要依赖 crates.io，按共享工作流的供应链检查自行处理，不要把审计文件提交进 next。
4. 工具链用仓库根的 `rust-toolchain.toml`，不要改成浮动的 `stable`。

本仓库不提交 `deny.toml`。共享工作流会从调用方仓库向上查找；找不到时使用 `burncloud/ci` 里的默认 `deny.toml`。只有策略和默认值不同时才在调用方提交自己的文件，而那个文件一旦提交就受保护。

## 仓库设置

下面是本仓库和业务仓库都要遵守的设置。这里不改组织设置，也不改任何仓库的规则集。

调用方工作流 `.github/workflows/ci.yml` 的名字是 `CI`，不要改成 `Rust`。`uses` 用 `@latest`。共享工作流合入 `main` 并通过该提交的检查后，由发布方把 `latest` 移到该提交。其他浮动名（`v1`、`main` 等）仍然禁止。检查名里的 `rust /` 来自 job id `rust`。

### 仓库必须公开

仓库必须是 public。GitHub 免费套餐下，私有仓库用不了规则集和分支保护。

### 单仓库规则集或分支保护

规则集 JSON 以 [burncloud/ci 的 `docs/rulesets/crate-main.json`](https://github.com/burncloud/ci/blob/main/docs/rulesets/crate-main.json) 为准。本仓库不复制这份 JSON。

在 `main` 上按那份 JSON 配置本仓库自己的规则集：

- 禁止直接推送，禁止强推，合并必须走 pull request。
- 至少 1 人批准，并且要求 Code Owner 审批。
- 推了新提交之后，已有批准作废，需要重新审批。
- 必需状态检查使用下面实测的 `rust / ...` 名字。每一项的 `integration_id` 都是 `15368`（GitHub Actions）。`rust / resolve` 的结论是 skipped，不要把它设为必需检查。
- `bypass_actors` 使用 `{"actor_type":"RepositoryRole","actor_id":5,"bypass_mode":"pull_request"}`。这是仓库管理员，而且只能在 pull request 里绕过，用来合并改了受保护路径的 PR。
- 免费套餐没有 `evaluate`。规则集先以 Disabled 建立，把 API 读回的内容和 `crate-main.json` 核对一致，再改成 Active。

仓库设置里还要做两件事：外部贡献者的 pull request 在跑 Actions 之前必须先批准；关闭「允许 GitHub Actions 创建和批准 PR」。

这次 pull request 实测到的 20 个检查名：

| 检查名 | 设为必需 |
| --- | --- |
| `rust / lint / fmt` | 是 |
| `rust / lint / clippy` | 是 |
| `rust / lint / comments` | 是 |
| `rust / lint / unsafe` | 是 |
| `rust / test / cargo-test` | 是 |
| `rust / test / doc-test` | 是 |
| `rust / test / cargo-doc` | 是 |
| `rust / test / msrv` | 是 |
| `rust / test / extra-targets` | 是 |
| `rust / test / wit` | 是 |
| `rust / test / proptest` | 是 |
| `rust / test / fuzz` | 是 |
| `rust / test / mutants` | 是 |
| `rust / supply-chain / deny` | 是 |
| `rust / supply-chain / audit` | 是 |
| `rust / supply-chain / vet` | 是 |
| `rust / api / semver` | 是 |
| `rust / api / capabilities` | 是 |
| `rust / protect / protected-paths` | 是 |
| `rust / resolve` | 否。结论是 skipped |

### 审批账号

`.github/CODEOWNERS` 用前导斜杠写出仓库根上的受保护路径。`**/Cargo.toml` 和 `**/build.rs` 覆盖 workspace 成员的清单和构建脚本。`Cargo.lock` 不在里面。

每一行是 `@rustburn` 和 `@ivories`。rustburn 写代码，是仓库所有者，紧急时走管理员在 pull request 里的 bypass。ivories（GitHub id 12606587）负责审批，是 Code Owner。配好后执行：

```bash
gh api repos/{owner}/{repo}/codeowners/errors
```

返回的 `errors` 必须为空。然后再启用上一节的 Code Owner 审批。

### 局限

pull request 的作者可以修改 `.github/workflows/ci.yml`，例如换掉 `uses`，或把 job 改成空的。调用方这份 YAML 挡不住这种修改。`.github/` 已经交给 CODEOWNERS，安全性靠审批账号批准这些改动来兜底。

## 受保护、不能在 pull request 里改的路径

名单来自 `burncloud/ci` 的 `scripts/check-protected-paths.sh`。调用方不传 `protected-paths` 时用这份默认列表。名单匹配的是新增、修改和删除。

| 路径 | 含义 |
| --- | --- |
| `.github/` | 工作流和 Actions 配置，包含本仓库的 `ci.yml` |
| `.cargo/` | cargo 配置 |
| `vendor/` | 厂商化依赖 |
| `contracts/` | 契约文件 |
| `supply-chain/` | `cargo vet` 的审计策略 |
| `clippy.toml` | Clippy 配置 |
| `rustfmt.toml` | rustfmt 配置 |
| `deny.toml` | cargo-deny 配置 |
| `rust-toolchain` | 旧式工具链文件 |
| `rust-toolchain.toml` | 钉死的工具链 |
| `unsafe-crates.txt` | 允许使用 unsafe 的包名 |
| 删除仓库根 `Cargo.toml` | 不允许拿掉清单 |
| `Cargo.toml` 的 `lints`、`workspace.lints`、`patch`、`replace` | 用 TOML 解析后比较，内容变化即失败 |

豁免只在调用方和工作流定义仓库都是 `burncloud/ci` 时生效。本仓库改这些路径会失败。

包名、`rust-version`、`publish` 和库代码不在上面的表里，可以在 pull request 中修改。`[lints]` 不行。

## 本地复现

需要 bash、jq、python3，以及 `rust-toolchain.toml` 里的 `1.100.0`（含 `clippy` 和 `rustfmt`）。在仓库根执行：

```bash
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings -W clippy::pedantic -D clippy::allow_attributes_without_reason
cargo test --locked --workspace --all-targets --all-features
cargo test --locked --workspace --doc
RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --no-deps --all-features
```

供应链三项需要与 `burncloud/ci` 相同的工具版本：cargo-deny 0.22.0、cargo-audit 0.23.0、cargo-vet 0.10.3。本仓库没有 `deny.toml`，deny 要显式指向那次提交里的默认文件：

```bash
git clone https://github.com/burncloud/ci.git .burncloud-ci
git -C .burncloud-ci checkout latest
cargo deny --config .burncloud-ci/deny.toml --manifest-path Cargo.toml check
cargo audit
bash .burncloud-ci/scripts/run-cargo-vet.sh .
bash .burncloud-ci/scripts/check-unsafe.sh .
```

`cargo audit` 在没有 `Cargo.lock` 时会失败，所以锁文件必须提交。本仓库没有第三方依赖，供应链检查使用共享工作流的临时空策略。
