//! 最小 CLI 骨架：M0 只验证工程门禁可跑，子命令随 M1 落地。

fn main() {
    println!(
        "device-model-platform {}",
        device_model_platform::CRATE_VERSION
    );
}
