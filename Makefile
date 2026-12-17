APP = target/release/cairn gui
ifeq ($(shell uname),Darwin)
APP = dist/cairn.app/Contents/MacOS/cairn gui
endif

# The identity that signs the app built here: the same each build, so the keychain keeps its "Always allow".
SIGN = cairn dev

build:
	cargo build --release -p cairn
ifeq ($(shell uname),Darwin)
	scripts/notifier.sh
	CI=true cargo packager --release -p cairn --formats app
	if security find-identity -p codesigning | grep -q '"$(SIGN)"'; then codesign --force -s "$(SIGN)" dist/cairn.app; fi
endif

# Makes the signing identity once, in the login keychain.
identity:
	d=$$(mktemp -d) && cd $$d && \
	openssl req -x509 -newkey rsa:2048 -keyout key.pem -out cert.pem -days 3650 -nodes -subj "/CN=$(SIGN)" \
	  -addext "extendedKeyUsage=critical,codeSigning" -addext "keyUsage=critical,digitalSignature" && \
	openssl pkcs12 -export -legacy -out id.p12 -inkey key.pem -in cert.pem -passout pass:cairn && \
	security import id.p12 -k login.keychain-db -P cairn -T /usr/bin/codesign && \
	rm -rf $$d

# A home, a socket, a keychain and Claude folders of its own under target/$(1): the installed cairn is never touched.
sandbox = HOME=$(CURDIR)/target/$(1) XDG_DATA_HOME=$(CURDIR)/target/$(1)/data CAIRN_SOCKET=cairn-$(1).sock CAIRN_KEYCHAIN=$(CURDIR)/target/$(1)/keys CLAUDE_CONFIG_DIR=$(CURDIR)/target/$(1)/claude CAIRN_ASKS=$(CURDIR)/target/$(1)/asks

DEV = $(call sandbox,dev)

# The window from the source, on a board of its own.
run: build
	mkdir -p target/dev
	-$(DEV) $(APP)
	-$(DEV) target/release/cairn node stop

# The fixtures write their Claude sessions and asks beside the board: the node reads them there.
FIXTURES = $(call sandbox,fixtures) CAIRN_WORKSPACE=$(CURDIR)/target/fixtures/board CAIRN_DEBUG=1 CLAUDE_CONFIG_DIR=$(CURDIR)/target/fixtures/board/claude CAIRN_ASKS=$(CURDIR)/target/fixtures/board/asks

# The window on a board full of believable work, made again each time.
fixtures: build
	-$(FIXTURES) target/release/cairn node stop
	rm -rf target/fixtures
	mkdir -p target/fixtures
	$(FIXTURES) target/release/cairn fixtures
	-$(FIXTURES) $(APP)
	$(FIXTURES) target/release/cairn node stop

# While make fixtures runs, from another terminal: each notification, a reminder of task 1 within two minutes and three sessions that start to wait.
notify:
	$(FIXTURES) target/release/cairn task edit 1 --remind '=0' --deadline "$$(date -v+2M '+%Y-%m-%d %H:%M' 2>/dev/null || date -d '+2 min' '+%Y-%m-%d %H:%M')"
	$(FIXTURES) target/release/cairn fixtures --notify

# Makes the next version and tags it here; see the Release section of ARCHITECTURE.md.
release:
	@scripts/release.sh

# Says the tag make release would make.
next-version:
	@scripts/release.sh next

# Takes away what the builds, the coverage and the fuzzing leave.
clean:
	cargo clean
	rm -rf fuzz/target dist

VERSION ?= $(shell git tag --sort=-v:refname -l 'v*' | head -1)

site:
	cargo xtask site --out target/site --version $(VERSION)
	@echo http://localhost:8000
	python3 -m http.server 8000 -d target/site
