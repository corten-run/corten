# The machine that serves the site, the address it is reached at and the name that points there
# (../README.md). The machine sets itself up as it first starts, from the files beside this
# directory, so a change to any of them makes a new machine and removes the old one.

locals {
  zone    = coalesce(var.zone, var.domain)
  record  = var.domain == local.zone ? "@" : trimsuffix(var.domain, ".${local.zone}")
  machine = coalesce(var.machine, "a DigitalOcean droplet, ${var.size} in ${var.region}")

  # What the machine is handed as it starts (cloud-init). Files go over gzipped and in base64,
  # so nothing in them is read as YAML, and the whole stays well under the 64 KiB DigitalOcean
  # takes as user data.
  files = {
    "/root/deploy/provision.sh"                    = file("${path.module}/../provision.sh")
    "/root/deploy/nginx.conf"                      = file("${path.module}/../nginx.conf")
    "/root/deploy/corten-site.service"             = file("${path.module}/../corten-site.service")
    "/root/deploy/corten-examples.slice"           = file("${path.module}/../corten-examples.slice")
    "/root/deploy/corten-example-reset@.service"   = file("${path.module}/../corten-example-reset@.service")
    "/root/deploy/corten-watchlist.service"        = file("${path.module}/../corten-watchlist.service")
    "/root/deploy/corten-watchlist-reset.timer"    = file("${path.module}/../corten-watchlist-reset.timer")
    "/root/deploy/corten-card-market.service"      = file("${path.module}/../corten-card-market.service")
    "/root/deploy/corten-card-market-reset.timer"  = file("${path.module}/../corten-card-market-reset.timer")
    "/root/deploy/corten-seller-desk.service"      = file("${path.module}/../corten-seller-desk.service")
    "/root/deploy/corten-seller-desk-reset.timer"  = file("${path.module}/../corten-seller-desk-reset.timer")
    "/root/deploy/corten-deck-builder.service"     = file("${path.module}/../corten-deck-builder.service")
    "/root/deploy/corten-deck-builder-reset.timer" = file("${path.module}/../corten-deck-builder-reset.timer")
    "/root/deploy/corten-ui-gallery.service"       = file("${path.module}/../corten-ui-gallery.service")
    "/root/deploy/corten-ui-gallery-reset.timer"   = file("${path.module}/../corten-ui-gallery-reset.timer")
    "/root/deploy/corten-auction-room.service"     = file("${path.module}/../corten-auction-room.service")
    "/root/deploy/corten-auction-room-reset.timer" = file("${path.module}/../corten-auction-room-reset.timer")
    "/root/deploy/boot.sh"                         = file("${path.module}/boot.sh")
    "/root/deploy/handover.sh"                     = file("${path.module}/handover.sh")
    "/root/deploy/deploy.pub"                      = "${trimspace(var.deploy_key)}\n"
    "/root/deploy/handover.pub"                    = "${trimspace(var.handover_key)}\n"
    "/etc/systemd/system/corten-site-boot.service" = file("${path.module}/corten-site-boot.service")
    # Read by boot.sh as shell. Each value is checked to hold no quote (variables.tf), the size
    # and region in the third among them.
    "/root/deploy/site.conf" = join("", [
      "domain='${var.domain}'\n",
      "email='${var.email}'\n",
      "machine='${local.machine}'\n",
      "redirects='${join(" ", var.redirects)}'\n",
      "examples='${join(" ", var.examples)}'\n",
    ])
  }

  cloud_config = {
    # No password signs in over SSH: the deploy key, the keys in `admin_keys`, or the console.
    ssh_pwauth = false
    # The host key is the same on every machine made here, so the Site workflow, which is told
    # that key once, knows a new machine as the host it already trusts.
    ssh_keys = {
      ed25519_private = "${trimspace(var.host_key)}\n"
      ed25519_public  = trimspace(var.host_key_public)
    }
    write_files = [
      for path, content in local.files : {
        path        = path
        encoding    = "gz+b64"
        content     = base64gzip(content)
        permissions = startswith(path, "/etc/systemd/") ? "0644" : "0600"
      }
    ]
    runcmd = [
      ["systemctl", "daemon-reload"],
      ["systemctl", "enable", "--now", "--no-block", "corten-site-boot.service"],
    ]
  }
  user_data = "#cloud-config\n${yamlencode(local.cloud_config)}"
}

resource "digitalocean_tag" "site" {
  name = "corten-site"
}

# The address stays when the machine is replaced, so the name never has to move. It names its
# machine itself, so a replacement changes it in place: a separate assignment is replaced
# instead, and its old half is removed before the new machine exists. The machine it names is
# read through `served` below, so it moves only once the new machine answers as the site.
resource "digitalocean_reserved_ip" "site" {
  region     = var.region
  droplet_id = terraform_data.served.output
}

# What stands between a new machine and the address. `relay.sh` runs where this is applied,
# once the new droplet exists: it carries the certificate and the release being served from
# the old machine to the new one, and ends when the new one answers as the site. Only then
# does the address move, and the old machine is removed after that. Where it fails, the apply
# fails with the address still on the old machine. The handover key's private half is read
# from the environment of whoever applies (HANDOVER_KEY), so it is in no plan and no state.
resource "terraform_data" "served" {
  triggers_replace = digitalocean_droplet.site.id
  input            = digitalocean_droplet.site.id

  provisioner "local-exec" {
    command = "bash ${path.module}/relay.sh"
    environment = {
      DOMAIN          = var.domain
      NEW             = digitalocean_droplet.site.ipv4_address
      HOST_KEY_PUBLIC = trimspace(var.host_key_public)
    }
  }

  lifecycle {
    create_before_destroy = true
  }
}

resource "digitalocean_droplet" "site" {
  name      = "corten-site"
  image     = "ubuntu-26-04-x64"
  size      = var.size
  region    = var.region
  ssh_keys  = var.admin_keys
  tags      = [digitalocean_tag.site.id]
  user_data = local.user_data

  # The new machine is made, and serves, before the address moves to it (`served` above), and
  # the old one goes after that: a machine that cannot be made, or does not come to serve,
  # leaves the old one serving. Where nothing could be handed to the new machine, the address
  # moves first and the site is away until that machine has a certificate and a release.
  lifecycle {
    create_before_destroy = true

    # DigitalOcean refuses user data over 64 KiB as the machine is made; this refuses it at plan.
    precondition {
      condition     = length(local.user_data) <= 65536
      error_message = "The files handed to the machine come to more than the 64 KiB DigitalOcean takes as user data."
    }
  }
}

# The machine's own firewall (ufw, ../provision.sh) allows the same three ports. This one is by
# tag, so it holds for a machine before the machine has set its own.
resource "digitalocean_firewall" "site" {
  name = "corten-site"
  tags = [digitalocean_tag.site.id]

  dynamic "inbound_rule" {
    for_each = ["22", "80", "443"]
    content {
      protocol         = "tcp"
      port_range       = inbound_rule.value
      source_addresses = ["0.0.0.0/0", "::/0"]
    }
  }

  dynamic "outbound_rule" {
    for_each = ["tcp", "udp"]
    content {
      protocol              = outbound_rule.value
      port_range            = "1-65535"
      destination_addresses = ["0.0.0.0/0", "::/0"]
    }
  }
  outbound_rule {
    protocol              = "icmp"
    destination_addresses = ["0.0.0.0/0", "::/0"]
  }
}

# The zone's records are served by DigitalOcean once the registrar names its servers
# (ns1, ns2 and ns3.digitalocean.com) as the zone's own.
resource "digitalocean_domain" "site" {
  count = var.manage_dns ? 1 : 0
  name  = local.zone
}

resource "digitalocean_record" "site" {
  count  = var.manage_dns ? 1 : 0
  domain = digitalocean_domain.site[0].id
  type   = "A"
  name   = local.record
  value  = digitalocean_reserved_ip.site.ip_address
  ttl    = 300

  lifecycle {
    precondition {
      condition     = var.domain == local.zone || endswith(var.domain, ".${local.zone}")
      error_message = "The site's name is not in the zone given: its record would be written under another name."
    }
  }
}

# A name that sends its visitors to the site's reaches the same machine, which answers it with
# where the site is (../nginx.conf).
resource "digitalocean_record" "redirect" {
  for_each = var.manage_dns ? toset(var.redirects) : toset([])
  domain   = digitalocean_domain.site[0].id
  type     = "A"
  name     = each.value == local.zone ? "@" : trimsuffix(each.value, ".${local.zone}")
  value    = digitalocean_reserved_ip.site.ip_address
  ttl      = 300

  lifecycle {
    precondition {
      condition     = each.value == local.zone || endswith(each.value, ".${local.zone}")
      error_message = "A name that redirects is not in the zone given: its record would be written under another name."
    }
  }
}

resource "digitalocean_record" "example" {
  for_each = var.manage_dns ? toset(var.examples) : toset([])
  domain   = digitalocean_domain.site[0].id
  type     = "A"
  name     = each.value == local.zone ? "@" : trimsuffix(each.value, ".${local.zone}")
  value    = digitalocean_reserved_ip.site.ip_address
  ttl      = 300

  lifecycle {
    precondition {
      condition     = each.value == local.zone || endswith(each.value, ".${local.zone}")
      error_message = "An example name is not in the zone given: its record would be written under another name."
    }
  }
}

resource "digitalocean_record" "spf" {
  count  = var.manage_dns && var.refuse_mail ? 1 : 0
  domain = digitalocean_domain.site[0].id
  type   = "TXT"
  name   = "@"
  value  = "v=spf1 -all"
  ttl    = 3600
}

resource "digitalocean_record" "dmarc" {
  count  = var.manage_dns && var.refuse_mail ? 1 : 0
  domain = digitalocean_domain.site[0].id
  type   = "TXT"
  name   = "_dmarc"
  value  = "v=DMARC1; p=reject; sp=reject; adkim=s; aspf=s"
  ttl    = 3600
}
