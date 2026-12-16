.PHONY: get format analyze test gate apk build-ios openspec verify clean

# JDK 21 is required for apk builds: Gradle here does not run on newer JDKs. Set JAVA_HOME in the environment.
FLUTTER ?= flutter
DART ?= dart
SOURCES = app packages tool

get: ## resolve the whole workspace into the single root pubspec.lock
	$(FLUTTER) pub get

format: ## fail when any Dart file is not formatted
	$(DART) format --set-exit-if-changed $(SOURCES)

analyze: ## static analysis with infos as errors
	$(FLUTTER) analyze --fatal-infos $(SOURCES)

test: ## every package's tests; core is pure Dart, the others need the Flutter SDK
	cd packages/core && $(DART) test
	cd packages/infrastructure && $(FLUTTER) test
	cd packages/features && $(FLUTTER) test
	cd tool/architecture_gate && $(DART) test
	cd app && $(FLUTTER) test

gate: ## architecture gate: dependency direction and forbidden patterns
	$(DART) run tool/architecture_gate/bin/architecture_gate.dart

apk: ## debug Android build
	cd app && $(FLUTTER) build apk --debug

build-ios: ## debug iOS simulator build without code signing
	cd app && $(FLUTTER) build ios --simulator --no-codesign --debug

openspec: ## validate every spec under openspec/
	npx -y @fission-ai/openspec@latest validate --all --strict --no-interactive

verify: get format analyze test gate apk openspec ## everything CI runs

clean:
	rm -rf app/build packages/*/.dart_tool tool/architecture_gate/.dart_tool .dart_tool
