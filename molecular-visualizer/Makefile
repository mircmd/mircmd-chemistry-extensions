INSTALL_DIR ?= $(HOME)/.config/mircmd/extensions/mircmd/chemistry-molecular-visualizer

.PHONY: init build install clean
init:
	rustup target add wasm32-wasip2

build:
	cargo build --target wasm32-wasip2 --release

install: build
	rm -rf "$(INSTALL_DIR)"
	mkdir -p "$(INSTALL_DIR)"
	cp manifest.yaml "$(INSTALL_DIR)/"
	cp target/wasm32-wasip2/release/molecular_visualizer_extension.wasm "$(INSTALL_DIR)/extension.wasm"

clean:
	cargo clean
