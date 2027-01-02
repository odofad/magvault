# Updating Magvault (server admin)

**Who this is for:** the server's admin.

**When:** there is a newer version. A server set up by hand, before the packages, follows [Set up the server](set-up-a-server.md), "An older server", instead.

## Steps

1. Choose a quiet time: no card being taken in, no export or copy running.
2. **The server first.** Close Magvault there, and install the newer `magvault` and `magvault-server` packages the same way you installed the first ones.
3. Open Magvault. It may say that the server was made by an older version, or that it has no administrator. Then check or pick the administrator, press `Enter`, and give the password of the account you are logged in as. Read the dashboard.
4. **Then each client.** Close Magvault, install the newer packages the same way, and open it.

**It worked when:** the server's dashboard shows no new problem, and each client's dashboard says the server answers.

**If it did not:** see [troubleshooting](troubleshooting.md), and write down the message. Do not delete anything.

Status: Magvault 0.1.0 alpha 1, 28 December 2026. Written from how the packages are built. An update from one package version to the next has not been tried.
