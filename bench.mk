# RV64-VM vs QEMU-user CoreMark 对比测试
#
# 用法:
#   make -f bench.mk          # 运行对比测试
#   make -f bench.mk build    # 仅编译 coremark
#   make -f bench.mk clean    # 清理编译产物

# 配置
RV64VM := ./target/release/rv64-vm
QEMU := qemu-riscv64
COREMARK := benchmark/coremark.exe
ITERATIONS := 6000

# 使用系统 riscv64 交叉编译工具链（默认 rv64gc）
CC := riscv64-linux-gnu-gcc
CFLAGS := -O2 -static -march=rv64gc -mabi=lp64d

.PHONY: all build bench bench-rv64vm bench-qemu clean

all: bench

# 编译 coremark
$(COREMARK):
	cd benchmark && $(CC) $(CFLAGS) -I. -Iposix \
		-DITERATIONS=$(ITERATIONS) -DPERFORMANCE_RUN=1 \
		-DFLAGS_STR=\""$(CFLAGS)"\" \
		core_main.c core_list_join.c core_matrix.c core_state.c core_util.c posix/core_portme.c \
		-o coremark.exe

build: $(COREMARK)

# 确保 rv64-vm 已编译
$(RV64VM):
	cargo build --release

# 运行对比测试
bench: $(COREMARK) $(RV64VM)
	@echo "========================================"
	@echo "CoreMark 对比测试 (iterations=$(ITERATIONS))"
	@echo "========================================"
	@echo ""
	@echo ">>> RV64-VM 模拟器"
	@echo "----------------------------------------"
	$(RV64VM) $(COREMARK)
	@echo ""
	@echo ">>> QEMU-user (qemu-riscv64)"
	@echo "----------------------------------------"
	$(QEMU) $(COREMARK)
	@echo ""
	@echo "========================================"
	@echo "测试完成"
	@echo "========================================"

# 单独运行 rv64-vm
bench-rv64vm: $(COREMARK) $(RV64VM)
	@echo ">>> RV64-VM 模拟器"
	@time $(RV64VM) $(COREMARK)

# 单独运行 qemu
bench-qemu: $(COREMARK)
	@echo ">>> QEMU-user (qemu-riscv64)"
	@time $(QEMU) $(COREMARK)

clean:
	rm -f $(COREMARK) benchmark/*.o benchmark/linux/*.o benchmark/run*.log
