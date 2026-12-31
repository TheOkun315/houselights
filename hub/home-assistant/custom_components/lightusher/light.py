"""One light for each that the hubs have. On and off, for that is what the hubs do."""

from __future__ import annotations

from typing import Any

from homeassistant.components.light import ColorMode, LightEntity
from homeassistant.core import HomeAssistant, callback
from homeassistant.exceptions import HomeAssistantError
from homeassistant.helpers.device_registry import DeviceInfo
from homeassistant.helpers.dispatcher import async_dispatcher_connect
from homeassistant.helpers.entity_platform import AddConfigEntryEntitiesCallback

from . import LightUsherEntry, signal
from .const import DOMAIN
from .hub import Building, NotDoneError


async def async_setup_entry(hass: HomeAssistant, entry: LightUsherEntry, add: AddConfigEntryEntitiesCallback) -> None:
    """Those LightUsher told of at once, and others as the hubs speak of them."""
    building = entry.runtime_data
    known: set[str] = set()

    @callback
    def look() -> None:
        new = (building.setup.names.keys() | building.lights.keys()) - known
        known.update(new)
        if new:
            add(HubLight(building, light, signal(entry)) for light in sorted(new))

    entry.async_on_unload(async_dispatcher_connect(hass, signal(entry), look))
    look()


class HubLight(LightEntity):
    """What it shows is what the light itself has said, never what it was asked to do."""

    _attr_has_entity_name = True
    _attr_name = None
    _attr_should_poll = False
    _attr_color_mode = ColorMode.ONOFF
    _attr_supported_color_modes = {ColorMode.ONOFF}

    def __init__(self, building: Building, light: str, signal: str) -> None:
        self._building, self._light, self._signal = building, light, signal
        name, room = building.setup.names.get(light, ("", ""))
        self._attr_unique_id = light
        self._attr_device_info = DeviceInfo(
            identifiers={(DOMAIN, light)},
            name=name or f"Light {light[10:16]}{'' if light.endswith(':1') else light[16:]}",
            manufacturer="LightUsher",
            model="Light of a building hub",
            suggested_area=room or None,
        )

    async def async_added_to_hass(self) -> None:
        """Hears of every change from now on."""
        self.async_on_remove(async_dispatcher_connect(self.hass, self._signal, self.async_write_ha_state))

    @property
    def capability_attributes(self) -> dict[str, Any]:
        """LightUsher leaves out what has this, or it would offer its own lights as Home Assistant's. Said here because this also stays while the hub is away."""
        return {**(super().capability_attributes or {}), DOMAIN: True}

    @property
    def available(self) -> bool:
        """The hub that is asked has it."""
        return self._light in self._building.lights

    @property
    def is_on(self) -> bool | None:
        """None until it has said so."""
        return self._building.lights.get(self._light)

    async def async_turn_on(self, **kwargs: Any) -> None:
        """Waits for the light's own word."""
        await self._switch(True)

    async def async_turn_off(self, **kwargs: Any) -> None:
        """Waits for the light's own word."""
        await self._switch(False)

    async def _switch(self, on: bool) -> None:
        try:
            await self._building.switch(self._light, on)
        except NotDoneError as err:
            raise HomeAssistantError(translation_domain=DOMAIN, translation_key="no_answer") from err
