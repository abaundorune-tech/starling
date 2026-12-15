# Experimental cloud planner for clones

After applying Preview 25, apply this overlay to add AI task to the dashboard
of a connected background clone. In Model settings, choose OpenAI or
OpenRouter and enter the model ID and an API key in the app. A ChatGPT
subscription does not supply an API key. The key is sealed by Android
Keystore and excluded from backup; no provider is contacted until a goal
is explicitly started.

The model sees the goal, the clone's nearby blocks, coordinates, inventory
and prior typed action outcomes. It chooses the next action after each
result. It cannot run free-form commands, chat, attack, craft or place
blocks. The local executor verifies every action. Breaking is opt-in and
only applies to observed nearby blocks. Stop cancels the goal, and switching
to the clone or transferring leadership also stops it. Requests are bounded
per goal and may incur charges from the selected provider.
