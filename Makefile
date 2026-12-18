# Version bump: make patch | make minor | make major
# Sets the new version in app/tauri.conf.json, app/Cargo.toml, core/Cargo.toml and Cargo.lock,
# commits and tags vX.Y.Z. Then `git push origin main vX.Y.Z` starts the release build.

CURRENT := $(shell sed -n 's/.*"version": "\([0-9.]*\)".*/\1/p' app/tauri.conf.json)

.PHONY: patch minor major version

version:
	@echo $(CURRENT)

patch: NEXT = $(shell echo $(CURRENT) | awk -F. '{print $$1"."$$2"."$$3+1}')
minor: NEXT = $(shell echo $(CURRENT) | awk -F. '{print $$1"."$$2+1".0"}')
major: NEXT = $(shell echo $(CURRENT) | awk -F. '{print $$1+1".0.0"}')

patch minor major:
	@test -z "$$(git status --porcelain)" || { echo "Des modifications ne sont pas commitées : commiter d'abord."; exit 1; }
	@sed -i.bak 's/"version": "$(CURRENT)"/"version": "$(NEXT)"/' app/tauri.conf.json
	@sed -i.bak 's/^version = "$(CURRENT)"/version = "$(NEXT)"/' app/Cargo.toml core/Cargo.toml
	@rm -f app/tauri.conf.json.bak app/Cargo.toml.bak core/Cargo.toml.bak
	@cargo update -q --offline -p compta-asl -p compta-asl-core
	@git commit -q -am "Version $(NEXT)"
	@git tag v$(NEXT)
	@echo "$(CURRENT) → $(NEXT), tag v$(NEXT) créé. Pour lancer la construction des installateurs :"
	@echo "  git push origin main v$(NEXT)"

run:
	cd app && cargo tauri dev
