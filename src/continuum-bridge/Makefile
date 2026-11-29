CARGO ?= cargo
TARGET := spheradian-continuum-bridge
BIN := target/release/$(TARGET)

.PHONY: all clean install

all: $(BIN)
	cp -f $(BIN) $(TARGET)

$(BIN): Cargo.toml src/main.rs
	$(CARGO) build --release --locked --offline

install: all
	install -D -m 0755 $(TARGET) $(DESTDIR)/usr/lib/spheradianos/$(TARGET)

clean:
	$(CARGO) clean
	rm -f $(TARGET)
