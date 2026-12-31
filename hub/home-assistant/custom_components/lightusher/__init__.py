"""The lights of LightUsher's building hubs in Home Assistant, also with the Mac off."""

from __future__ import annotations

from homeassistant.config_entries import ConfigEntry
from homeassistant.const import Platform
from homeassistant.core import HomeAssistant
from homeassistant.exceptions import ConfigEntryError
from homeassistant.helpers import device_registry as dr
from homeassistant.helpers.dispatcher import async_dispatcher_send

from .const import DOMAIN
from .hub import Building, CodeError, Setup

type LightUsherEntry = ConfigEntry[Building]


async def async_setup_entry(hass: HomeAssistant, entry: LightUsherEntry) -> bool:
    """Calls the hubs. One that is away is called again and again, so this does not wait for them."""
    try:
        setup = Setup.read(entry.data["code"])
    except CodeError as err:
        raise ConfigEntryError("The saved code from LightUsher cannot be read") from err
    asked_again = False

    def changed() -> None:
        nonlocal asked_again
        async_dispatcher_send(hass, signal(entry))
        if building.refused and not asked_again:  # somebody has given the hubs another key: a new code is needed
            asked_again = True
            entry.async_start_reauth(hass)

    building = entry.runtime_data = Building(setup, changed)
    await hass.config_entries.async_forward_entry_setups(entry, [Platform.LIGHT])
    await building.start()
    return True


async def async_unload_entry(hass: HomeAssistant, entry: LightUsherEntry) -> bool:
    """Hangs up."""
    if not await hass.config_entries.async_unload_platforms(entry, [Platform.LIGHT]):
        return False
    await entry.runtime_data.stop()
    return True


async def async_remove_config_entry_device(hass: HomeAssistant, entry: LightUsherEntry, device: dr.DeviceEntry) -> bool:
    """Only a light that the hubs do not have any more can be taken away here, and only a hub that is there can say so."""
    building: Building | None = getattr(entry, "runtime_data", None)
    if building is None or building.hub is None or building.hub.listing:
        return False
    return not any((DOMAIN, light) in device.identifiers for light in building.lights)


def signal(entry: LightUsherEntry) -> str:
    """Sent when a hub or a light has something new to say."""
    return f"{DOMAIN}_{entry.entry_id}"
