.PHONY: verify build test gate project app clean

# Warnings are errors for every compiler invocation here; the package itself never sets unsafeFlags.
SWIFT_FLAGS = -Xswiftc -warnings-as-errors
XCODE_FLAGS = SWIFT_TREAT_WARNINGS_AS_ERRORS=YES CODE_SIGNING_ALLOWED=NO
DERIVED = -derivedDataPath .build/xcode
SCHEME = Tasks

verify: build test gate app ## everything CI would run, on a macOS host with Xcode

build: ## compile the package
	swift build $(SWIFT_FLAGS)

test: ## run the package tests on the macOS host (no simulator needed)
	swift test $(SWIFT_FLAGS)

gate: ## architecture gate: dependency direction and forbidden patterns
	swift run $(SWIFT_FLAGS) ArchitectureGate

project: ## generate Tasks.xcodeproj from project.yml
	xcodegen generate

app: project ## the app compiles for the simulator in both configurations; Release enforces https
	for c in Debug Release; do \
		xcodebuild build -project Tasks.xcodeproj -scheme $(SCHEME) -configuration $$c \
			-destination 'generic/platform=iOS Simulator' $(DERIVED) $(XCODE_FLAGS) || exit 1; \
	done

clean:
	rm -rf .build DerivedData Tasks.xcodeproj
