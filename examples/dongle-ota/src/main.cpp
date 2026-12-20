/// @file main.cpp
/// @brief Disposable guest OTA exercise. Never deploy the HTTP updater to hardware.
#include <Arduino.h>
#include <Preferences.h>
#include <esp_ota_ops.h>
#include "fixture.h"
#if REV <= 2
#include <WiFi.h>
#if REV == 1
#include <HTTPClient.h>
#include <Update.h>
#else
#include <esp_https_ota.h>
#endif
#endif

#ifndef CONFIG_BOOTLOADER_APP_ROLLBACK_ENABLE
#error This diagnostic needs a rollback-enabled bootloader and application.
#endif

/// Delay automatic Arduino confirmation until the diagnostic makes a decision.
extern "C" bool verifyRollbackLater() { return true; }

/// Seed a synthetic setting only in the initial firmware. Subsequent revisions
/// must recover the exact value after every reset and slot change.
static bool configured() {
    Preferences prefs;
    if (!prefs.begin("ota-test", REV != 1)) return false;
    constexpr uint32_t marker = 0x62abe123;
    if (REV == 1 && !prefs.isKey("config")) prefs.putUInt("config", marker);
    return prefs.getUInt("config", 0) == marker;
}

#if REV <= 2
/// Use the framework's normal inactive-slot selection and image validation.
static bool download() {
    WiFi.persistent(false);
    WiFi.begin("OtaFixture");
    const auto start = millis();
    while (WiFi.status() != WL_CONNECTED) {
        if (millis() - start > 12000) return false;
        delay(50);
    }
#if REV == 1
    WiFiClient client;
    HTTPClient http;
    if (!http.begin(client, "http://" ENDPOINT "/update.bin") ||
        http.GET() != 200 || http.getSize() <= 0) return false;
    const size_t size = http.getSize();
    if (!Update.begin(size)) return false;
    if (Update.writeStream(http.getStream()) != size) {
        Update.abort();
        return false;
    }
    return Update.end();
#else
    esp_http_client_config_t cfg = {};
    cfg.url = "https://" ENDPOINT "/update.bin";
    cfg.cert_pem = ROOT_CA;
    cfg.timeout_ms = 15000;
    const auto result = esp_https_ota(&cfg);
    Serial.printf("HTTPS result=%s\n", esp_err_to_name(result));
    return result == ESP_OK;
#endif
}
#endif

/// Check the running partition before accepting, rejecting or abandoning a trial.
void setup() {
    Serial.begin(115200);
    const auto *running = esp_ota_get_running_partition();
    esp_ota_img_states_t state = ESP_OTA_IMG_UNDEFINED;
    esp_ota_get_state_partition(running, &state);
    Serial.printf("BOOT rev=%d slot=%s state=%d\n", REV, running->label, int(state));
    if (!configured()) {
        Serial.println("CONFIG FAILED");
        return;
    }
    if (state == ESP_OTA_IMG_PENDING_VERIFY) {
#if REV == 4
        Serial.println("SELFTEST FAILED");
        Serial.flush();
        esp_ota_mark_app_invalid_rollback_and_reboot();
        return;
#elif REV == 5
        Serial.println("RESET WITHOUT CONFIRM");
        Serial.flush();
        ESP.restart();
        return;
#else
        if (esp_ota_mark_app_valid_cancel_rollback() != ESP_OK) return;
#endif
    }
    Serial.printf("READY rev=%d config=ok\n", REV);
#if REV <= 2
    delay(250);
    if (!download()) {
        Serial.println("UPDATE REJECTED");
        return;
    }
    const auto *boot = esp_ota_get_boot_partition();
    Serial.printf("SELECT %s\n", boot->label);
    Serial.flush();
    ESP.restart();
#endif
}

/// Stay idle after an update failure or a confirmed final boot.
void loop() { delay(100); }
