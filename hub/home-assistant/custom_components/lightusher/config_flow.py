"""One thing to paste: what LightUsher copies under Building, Home Assistant."""

from __future__ import annotations

from collections.abc import Mapping
from typing import Any

import voluptuous as vol

from homeassistant.config_entries import SOURCE_REAUTH, SOURCE_RECONFIGURE, ConfigFlow, ConfigFlowResult
from homeassistant.helpers.selector import TextSelector, TextSelectorConfig, TextSelectorType

from .const import DOMAIN
from .hub import CodeError, RefusedError, Setup, reach

ASK = vol.Schema({vol.Required("code"): TextSelector(TextSelectorConfig(type=TextSelectorType.PASSWORD, autocomplete="off"))})


class LightUsherFlow(ConfigFlow, domain=DOMAIN):
    """The same question the first time, for new names or addresses, and when the hubs have another key."""

    VERSION = 1

    async def async_step_user(self, user_input: dict[str, Any] | None = None) -> ConfigFlowResult:
        """Asks for the code, and tries it."""
        errors = {}
        if user_input:
            try:
                setup = Setup.read(user_input["code"])
                await reach(setup)
            except CodeError:
                errors["code"] = "not_a_code"
            except RefusedError:
                errors["base"] = "refused"
            except OSError:
                errors["base"] = "cannot_connect"
            else:
                await self.async_set_unique_id(setup.building, raise_on_progress=False)
                if self.source in (SOURCE_REAUTH, SOURCE_RECONFIGURE):
                    entry = self._get_reauth_entry() if self.source == SOURCE_REAUTH else self._get_reconfigure_entry()
                    # The key may be another one, but one of the hubs has to be the same.
                    if not setup.hubs.keys() & Setup.read(entry.data["code"]).hubs.keys():
                        return self.async_abort(reason="other_building")
                    if any(e.entry_id != entry.entry_id and e.unique_id == setup.building for e in self._async_current_entries()):
                        return self.async_abort(reason="other_building")
                    return self.async_update_reload_and_abort(entry, unique_id=setup.building, data=user_input)
                self._abort_if_unique_id_configured(updates=user_input)
                return self.async_create_entry(title="LightUsher", data=user_input)
        return self.async_show_form(step_id="user", data_schema=ASK, errors=errors)

    async def async_step_reconfigure(self, user_input: dict[str, Any] | None = None) -> ConfigFlowResult:
        """A new code, with new names, rooms or hubs."""
        return await self.async_step_user(user_input)

    async def async_step_reauth(self, entry_data: Mapping[str, Any]) -> ConfigFlowResult:
        """The hubs do not take the old one any more."""
        return await self.async_step_user()
