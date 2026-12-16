CORE = $(wildcard src/nes/*.rs)
RUST = rustc --edition=2021 -Copt-level=z -Cpanic=abort -Clto=fat

ifeq ($(shell uname -s),Darwin)
nes: $(CORE) src/lib.rs src/mac.m Makefile
	mkdir -p build
	$(RUST) --crate-type staticlib src/lib.rs -o build/libnes.a
	clang -Oz -Wall -fobjc-arc -fno-modules -Wl,-dead_strip,-dead_strip_dylibs \
		src/mac.m build/libnes.a -framework Foundation -framework AppKit \
		-framework CoreGraphics -framework AudioToolbox -o nes
	strip nes
	rm -f build/libnes.a
else
nes: $(CORE) src/main.rs src/sdl.rs Makefile
	$(RUST) -Cstrip=symbols src/main.rs -o nes
endif

.PHONY: test
test:
	mkdir -p build
	rustc --edition=2021 --test src/nes/mod.rs -o build/tests
	./build/tests
