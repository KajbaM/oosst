# Run a range with the hub

The hub shows the lanes of a range on one screen. You can start the same match on all lanes, see the results of all lanes, and keep a copy of each finished session.

Each lane is a station with its own camera. The hub is a computer on the same network, without a camera.

## Before you start

- Each lane station is installed and calibrated. See the [quick start](../quick-start.md).
- Each lane station and the hub are on the same local network.
- The hub and all lane stations have the same OOSST version. Update them together, the hub first.
- On each lane station, set **Lane number** and **Lane name**: Settings → **Station**. Each lane needs its own number: a new station has the number 1. The hub sorts the lanes by the lane number, and it tells you when two lanes have the same number.
- On each lane station, turn on **LAN access**: Settings → **Station** → **Network**. Start the station again. The change applies after a restart.

## Start the hub

1. On the hub computer, start the hub. The browser shows the page **Range hub**.
   - Windows: in the start menu, click **OOSST range hub**. In the folder of the zip, double-click `oosst-hub.cmd`.
   - Linux with the `.deb` package: start **OOSST range hub** from the application menu.
   - Linux with the AppImage: start OOSST with the option `--hub` in a terminal. See [Run a command of OOSST](../troubleshooting.md#run-a-command-of-oosst).
2. Type the address of a lane station in **Station address**, for example `http://192.168.1.21:8080/`. The lane station shows its address in Settings → **Station** → **Network**.
3. Click **Add station**. The hub shows a tile for the lane.
4. Do steps 2 and 3 for each lane. The hub keeps the list when you start it again.

The hub connects only to stations on the local network.

The hub can also find the lane stations on the network by itself:

1. On the hub page, click **Settings**.
2. Turn on **LAN access**.
3. Start the hub again. The change applies after a restart. The hub shows a tile for each lane station that it finds.

With LAN access on, a tablet can also open the hub. Pair the tablet with **Add device** on the **Settings** page of the hub, as for a station. See [Coach view on a tablet](coach-view.md).

## Pair the hub with each lane

A new tile shows **Not paired**.

1. On the lane station, open Settings → **Station** → **Network**.
2. In **Role of the new device**, select **Coach**. With **Viewer**, which is selected at first, the hub can show the lane, but it cannot start sessions.
3. Click **Add device**. The station shows a PIN.
4. On the hub, type the PIN in **PIN of the station** on the tile of that lane. Click **Pair**. The tile shows **Connected** and the live target of the lane.

Do these steps one time for each lane. The hub keeps the pairing when you start it again.

## Follow the lanes

Each tile shows:

- the shooter of the session,
- the live target with the trace and the last shot,
- **Last score** and **Phase**,
- **Time left**: the time until the end of the phase. In a series with a time window, it also tells if the window is open. A phase without a time limit shows a dash,
- **Round trip**: the delay between the hub and the lane,
- the connection: **Connected**, **Connecting**, **Offline** or **Connection lost**.

To see more of a lane, click the name of its station. The full view of the station opens in a new tab. The first time, the station asks for a PIN: see [Coach view on a tablet](coach-view.md).

When a lane stops, its tile shows **Connection lost** and the time of the last data. The tile connects again when the lane starts again.

When a lane gets no data from its camera or its microphone, its tile tells this, for example **Camera lost**. The lane tries to open the device again. If the text stays, check the USB cable of the lane. For the reason, click the name of the station.

When a lane has one of these problems, the line **Lanes with a problem** above the range bar names it. Click the lane to go to its tile. With more than 12 lanes, the tiles are smaller, so that you see more lanes at the same time.

When the clock of a lane is wrong, its tile tells how much it is behind or ahead of the hub. The sessions of this lane then get a wrong date. A Raspberry Pi without internet can have a wrong clock: see [If the clock is wrong](../install/raspberry-pi.md#if-the-clock-is-wrong).

To remove a station that you do not use any more, click **Remove from the list** on its tile, then **Remove** with the name of the station. The tile of a lane that works does not have this button. The hub deletes the address and the pairing of the station. The collected sessions stay in the History of the hub.

The **Results** table below the tiles shows each lane with the shooter, the discipline, the shots, the total and the series totals. A new score shows in less than 1 second.

## Start a match on all lanes

1. Select the lanes: use the check box on each tile, or click **Select all**. The bar shows how many lanes you selected.
2. If a lane has a session, click **End**, then **End the selected lanes**. The lane ends its session and keeps the shots.
   The part **Set up a new session** opens when no selected lane runs a session. It closes when the lanes start, so you see more tiles. Click its title to open or close it.
3. Select the **Preset of a new session**, for example **ISSF 10 m Air Pistol – Qualification**. The list has only the built-in modes, because your own modes are not on all stations.
4. In **Shooters of a new session**, type the name of the shooter on each lane. The field suggests the names that the hub knows, and it shows the last shooter of the lane. Check each name before you continue. Leave a field empty for a session without a shooter.
   - To fill all lanes at the same time, copy the names from a spreadsheet and paste them into the first field. The names go to the lanes in order. If the first column has the lane numbers, copy it too: each name then goes to its lane. When a name has no lane, the hub shows **No selected lane for:** and the name.
5. Click **New session**. Each selected lane opens a session with this preset. The session is ready, but it does not start yet.
6. Click **Start** when the range officer gives the start. All selected lanes start at the same time. The bar shows the time between the starts, for example "within 6 ms".
7. Use **Next phase**, **Pause**, **Resume** and **End** in the same way.

When a lane does not do a command, its tile shows **Refused:** and the reason from the station. For example, a lane without calibration cannot open a camera session. The other lanes do the command.

- **Not sent:** the hub did not send the command to this lane, for example because the lane did not answer the last command yet.
- **No answer:** the hub does not know if the lane did the command. Look at the state on the tile before you send the command again.

A lane without power or network does not answer. The bar tells this after 1 second, and you can send the next command to the other lanes.

## Show the ranking

Click **Results** at the top of the hub page. The hub shows the places of all lanes in large text, for example on a television at the range. A new score changes the ranking in less than 1 second.

- Each discipline has its own ranking.
- Select **Decimal** or **Integer** in the toolbar. The ranking uses these scores.
- For equal totals, the hub uses the ISSF rule: the inner tens (only with integer scores), then the last 10 shots, the 10 shots before them, and so on, then each shot from the last one back. The row shows which step decided the place.
- **Sessions** is **On the lanes now** at first. The ranking then has only the present session of each lane.

To rank all relays of a competition together:

1. Set **Sessions** to **Of one day**. The ranking has all sessions of today, also the sessions that the lanes shoot now.
2. If the day has more than one event, select the **Event**, for example the qualification. Sessions with the simulator have their own event.
3. If a shooter can start more than one time, select **Only the best result of each shooter**.
4. To see an earlier day, change **Day**.

A session of an earlier relay shows when the hub has its copy (see [Find the finished sessions](#find-the-finished-sessions)). Correct a wrong shooter in the **History** of the hub.

To show the results on a television or a projector, click **Wall display**. The ranking fills the screen, without buttons. When the list is longer than the screen, it turns the page every 10 seconds. Press **Esc** to go back. If the screen goes dark after some minutes, change the power settings of that computer.

To give the results to other people:

- **Print** opens the print dialog of the browser. You can print the list or save it as a PDF file.
- **Share image** makes a picture of the ranking for social media. Type the name of the competition, select the format, then click **Save image**. The picture has the names of the shooters: share it only when they agree.
- **Export** saves the list as a CSV file for a spreadsheet. Select the file with the decimal comma if your spreadsheet uses a decimal comma.

The print and the file have the same rows as the page.

The ranking is a help for the range. The jury decides the official result.

## Find the finished sessions

The hub copies each finished session of each paired lane. Each lane keeps its own copy.

1. Click **History** at the top of the hub page. The hub shows its History with the sessions of all lanes.
2. Click a session to see the shots, the scores and the replay. See [History and replay](history-and-replay.md).
3. Click **Lanes** to go back to the tiles. The lanes stay connected.

A finished session shows in the History of the hub some seconds after its end.

The sessions of one shooter are together in the History, also when this person used different lanes: select the shooter in the filter.

## Correct the name of a shooter

- **A name with a typing error:** click **Settings** at the top of the hub page. Under **Shooters**, click **Edit** and correct the name. The next session of this shooter has the new name on the results board.
- **A session with the wrong shooter:** open the session in the **History** of the hub and click **Edit details**. Select the correct shooter. This changes only the copy on the hub. The lane keeps its session.

## Check

The tiles of all lanes show **Connected**. **Start** gives "applied on" with the number of the selected lanes.

## Next

- [Sessions](sessions.md)
- [Coach view on a tablet](coach-view.md)
