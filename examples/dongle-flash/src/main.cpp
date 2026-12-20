/// @file main.cpp
/// @brief Emulator-only NVS and final-sector diagnostic. Use disposable images.
#include <Arduino.h>
#include <Preferences.h>
#include <esp_partition.h>

/// Exercise the guest flash driver independently of host snapshot parsing.
/// @warning Erases the diagnostic probe sector on each boot.
static bool probe() {
    const auto *part = esp_partition_find_first(
        ESP_PARTITION_TYPE_DATA, ESP_PARTITION_SUBTYPE_ANY, "probe");
    if (!part || part->address != 0xfff000 || part->size != 4096 ||
        ESP.getFlashChipSize() != 16 * 1024 * 1024) return false;

    Preferences settings;
    if (!settings.begin("diagnostic", false)) return false;
    const uint32_t count = settings.getUInt("boots", 0);
    uint32_t previous;
    constexpr size_t tail = 4096 - sizeof(previous);
    if (esp_partition_read(part, tail, &previous, sizeof(previous)) != ESP_OK) return false;
    const uint32_t next = previous == UINT32_MAX ? 1 : previous + 1;
    uint32_t value;
    if (esp_partition_erase_range(part, 0, 4096) != ESP_OK ||
        esp_partition_read(part, tail, &value, sizeof(value)) != ESP_OK ||
        value != UINT32_MAX ||
        esp_partition_write(part, tail, &next, sizeof(next)) != ESP_OK ||
        esp_partition_read(part, tail, &value, sizeof(value)) != ESP_OK ||
        value != next || settings.putUInt("boots", count + 1) != sizeof(count)) return false;
    settings.end();
    Serial.printf("PASS nvs=%u tail=%u\n", unsigned(count + 1), unsigned(value));
    return true;
}

/// Run once per boot. The verifier waits for the completion marker.
void setup() {
    Serial.begin(115200);
    if (!probe()) Serial.println("FAIL");
}

/// Idle until the simulator stops.
void loop() { delay(100); }
