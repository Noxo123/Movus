# Microsoft account setup for Movus

1. Open Microsoft Entra admin center and register a new application.
2. Select personal Microsoft accounts as a supported account type (or a broader account type that includes them).
3. In Authentication, enable public-client flows/device-code flow. Movus does not use a client secret or redirect URI for this device-code flow.
4. Copy the Application (client) ID.
5. In PowerShell, set the user environment variable:

    [Environment]::SetEnvironmentVariable("MOVUS_MICROSOFT_CLIENT_ID", "YOUR_CLIENT_ID", "User")

6. Close every terminal/Movus process and reopen it. Start Movus, open Accounts, choose Connecter, visit the Microsoft URL and enter the one-time code.
7. Approve the Xbox/Minecraft access request. Movus checks the Xbox/XSTS exchange and then requests the Minecraft profile. Accounts without a Java profile/entitlement cannot use authenticated game launch.

## Security model

- Device-code flow uses Microsoft's hosted login page. Movus never collects a Microsoft password.
- Microsoft refresh/access tokens are written to Windows Credential Manager via the Windows-native keyring backend.
- Refresh is attempted before an authenticated launch.
- Never paste tokens into GitHub issues, screenshots, chat or source code.
- Removing the Windows Credential Manager entries logs the launcher out; a dedicated in-app logout action is planned.

## Troubleshooting

- MOVUS_MICROSOFT_CLIENT_ID missing: verify the variable and restart the terminal.
- Device code expired: restart the login flow and use the new code.
- Xbox/XSTS errors: verify that the Microsoft account can use Xbox services and approve the requested permissions.
- No Minecraft profile: the account does not currently expose a Minecraft Java profile to Minecraft Services. Check ownership/entitlement and profile setup.
