# 构建 release 可执行文件
build:
    cargo build --release --locked

# 发行前检查
check:
    cargo fmt --all --check
    cargo clippy --all-targets --all-features --locked -- -D warnings -D clippy::perf

# 清理构建产物
clean:
    cargo clean

# 格式化源码
fmt:
    cargo fmt
