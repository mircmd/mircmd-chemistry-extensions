INSTALL_DIR ?= $(HOME)/.config/mircmd/extensions/mircmd/chemistry-files-exporter

.PHONY: init build test install clean
init:
	rustup target add wasm32-unknown-unknown

build:
	cargo build --target wasm32-unknown-unknown --release

test:
	cargo test

install: build
	mkdir -p "$(INSTALL_DIR)"
	cp manifest.yaml "$(INSTALL_DIR)/"
	cp target/wasm32-unknown-unknown/release/files_exporter_extension.wasm "$(INSTALL_DIR)/extension.wasm"

clean:
	cargo clean
