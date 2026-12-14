RELEASE := release

WIN_CARGO="cargo.exe"

.PHONY: all clean cleanall cleanrelease install release lint

all: build/pam_wsl_hello.so build/WindowsHelloBridge.exe

build/pam_wsl_hello.so: | build
# Build the PAM lib from Linux
	cargo build --release -p wsl_hello_pam
	strip target/release/libpam_wsl_hello.so
	cp ./target/release/libpam_wsl_hello.so build/pam_wsl_hello.so

build/WindowsHelloBridge.exe: | build
# Build the authenticator from Windows
	$(WIN_CARGO) build -p win_hello_bridge --release
	strip target/release/WindowsHelloBridge.exe
	cp ./target/release/WindowsHelloBridge.exe ./build

build:
	mkdir -p build

clean:
	cargo clean

cleanall: clean

cleanrelease: cleanall
	rm -rf build
	rm -rf $(RELEASE)
	rm $(RELEASE).tar.gz

install: all
	./install.sh

release: all
	mkdir -p $(RELEASE)
	cp -R build $(RELEASE)/
	cp install.sh pam-config $(RELEASE)/
	tar cvzf $(RELEASE).tar.gz $(RELEASE)

# The windows crate family (0.62+) cannot build on non-Windows hosts
# (windows-future needs COM apartment internals), so clippy for
# win_hello_bridge runs in CI on a windows runner instead.
lint:
	shellcheck install.sh
	cargo clippy -p wsl_hello_pam -- -D warnings
