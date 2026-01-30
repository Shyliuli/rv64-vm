CC = riscv64-elf-gcc
OBJCOPY = riscv64-elf-objcopy
CFLAGS = -O2 -nostdlib -nostartfiles -march=rv64i -mabi=lp64 -Ttext=0

.PHONY: all run clean

all: test.bin

test.bin: test.c
	$(CC) $(CFLAGS) -o test.elf test.c
	$(OBJCOPY) -O binary test.elf test.bin

run: test.bin
	cargo run

clean:
	rm -f test.elf test.bin bubble.elf bubble.bin bubble.s
