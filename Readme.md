# About
  Linux Journald log viewer with systemd interaction.

# Features
  2 Http endpoints are exposed on port 3000. 

  The first is `/api` which exposes the Systemd functionality. With this enpoint we can make a query to see if a service is running:
  ``` bash
  localhost:3000/api?services=ufw
  ```
  Services takes a list sepperated by `,`.
  The endpoint responds with a json:
  
  ![api](images/api.png)

  The second endpoint is `/log`, this shows a small dashboard where we can query journald for logs. It also shows some simple system metrics with a refresh button:
  ![log](images/log2.png)

  When querying logs for a service or a container, a sticky bar on top of the logs section will appear indicating if the service or docker container is running:
  ![sticky](images/state.png)

  There are 3 options:
  * Kernel Logs
    This shows the kernel logs corresponding to the command `journalctl -k` or `dmesg`.

  * Service Unit Logs
    Here we enter a service e.g `ufw` (we dont need to add .service).
    This corresponds to the command `journalctl -u <unit>`.

  * Container Logs
    Again enter a container name e.g. `filebrowser`.
    This corresponds to the command `journalctl CONTAINER_NAME=<name>`.

  Output example:
  ![out](images/out.png)

# Notes
  * By default the log viewer shows the tail of the log with the last 50 lines.

  * Pipe container to journald example:
    ``` yaml
    logging:
      driver: journald
      options:
        tag: "{{.Name}}"
    ```

  * Nice things to pipe to journald
    * Nginx `accesss.log`
    * Netbird logs
    * Docker logs

  * Some of the metrics require `SAR` to be installed, from the `sysstat` package

  The kernel logs will show firewall blocks (maybe check logging is on if you are using UFW for example).

  In this repo is an example `.service` file so we can add this to run as a system service.
