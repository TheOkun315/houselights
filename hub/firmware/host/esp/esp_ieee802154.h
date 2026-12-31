#pragma once
#include <fstream>
enum ieee802154_coex_event_t { IEEE802154_HIGH = 1, IEEE802154_MIDDLE, IEEE802154_LOW, IEEE802154_IDLE };
struct esp_ieee802154_coex_config_t { ieee802154_coex_event_t idle, txrx, txrx_at; };
/** Who goes first on the one radio is written to "turns". */
inline void esp_ieee802154_set_coex_config(esp_ieee802154_coex_config_t c) { std::ofstream("turns", std::ios::app) << c.idle << c.txrx << c.txrx_at << "\n"; }
