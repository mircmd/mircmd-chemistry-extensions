# Build, package and install targets shared by the extensions (process protocol v1).
#
# An extension's Makefile sets the variables and includes this file:
#   EXECUTABLE     the name of the binary in target/release/
#   PACKAGE_FILES  other files of the package, paths relative to the extension (optional)
#   INSTALL_DIR    where `make install` puts the package
#
# `make package` assembles the installable package in target/package/:
#   manifest.yaml, bin/<platform>/<EXECUTABLE>, PACKAGE_FILES
# where <platform> is the host platform: macos-arm64, macos-x86_64, linux-arm64 or linux-x86_64.

UNAME_S := $(shell uname -s)
UNAME_M := $(shell uname -m)

ifeq ($(UNAME_S),Darwin)
OS := macos
else ifeq ($(UNAME_S),Linux)
OS := linux
else
$(error Unsupported OS $(UNAME_S): extensions are built for macOS and Linux)
endif

ifneq ($(filter arm64 aarch64,$(UNAME_M)),)
ARCH := arm64
else ifeq ($(UNAME_M),x86_64)
ARCH := x86_64
else
$(error Unsupported CPU $(UNAME_M))
endif

PLATFORM := $(OS)-$(ARCH)
PACKAGE_DIR := target/package

.PHONY: build test package install clean

build:
	cargo build --release

test:
	cargo test

package: build
	rm -rf "$(PACKAGE_DIR)"
	mkdir -p "$(PACKAGE_DIR)/bin/$(PLATFORM)"
	cp manifest.yaml "$(PACKAGE_DIR)/"
	cp "target/release/$(EXECUTABLE)" "$(PACKAGE_DIR)/bin/$(PLATFORM)/"
	$(foreach file,$(PACKAGE_FILES),mkdir -p "$(PACKAGE_DIR)/$(dir $(file))" && cp -R "$(file)" "$(PACKAGE_DIR)/$(file)";)

install: package
	rm -rf "$(INSTALL_DIR)"
	mkdir -p "$(INSTALL_DIR)"
	cp -R "$(PACKAGE_DIR)/." "$(INSTALL_DIR)/"

clean:
	cargo clean
