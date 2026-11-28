INSTALL_DIR ?= $(HOME)/.config/mircmd/extensions/mircmd/chemistry-cartesian-editor

.PHONY: init build test install clean
init:
	rustup target add wasm32-unknown-unknown

build:
	cargo build --target wasm32-unknown-unknown --release

test:
	cargo test

install: build
	rm -rf "$(INSTALL_DIR)"
	mkdir -p "$(INSTALL_DIR)"
	cp manifest.yaml "$(INSTALL_DIR)/"
	cp target/wasm32-unknown-unknown/release/cartesian_editor_extension.wasm "$(INSTALL_DIR)/extension.wasm"

clean:
	cargo clean
