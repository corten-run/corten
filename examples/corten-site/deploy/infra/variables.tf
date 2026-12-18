variable "domain" {
  description = "The name the site is served at, such as example.com or www.example.com."
  type        = string
  validation {
    condition     = can(regex("^([a-z0-9]([a-z0-9-]*[a-z0-9])?\\.)+[a-z]{2,}$", var.domain))
    error_message = "Give the name alone, in lower case: no scheme, path or port."
  }
}

variable "zone" {
  description = "The DNS zone the name is in, where that is not the name itself (example.com for www.example.com)."
  type        = string
  default     = null
}

variable "redirects" {
  description = "Other names in the zone that send their visitors to the site's name, such as www.example.com for example.com. The certificate holds each of them."
  type        = list(string)
  default     = []
  validation {
    condition     = alltrue([for name in var.redirects : can(regex("^([a-z0-9]([a-z0-9-]*[a-z0-9])?\\.)+[a-z]{2,}$", name))])
    error_message = "Give each name alone, in lower case: no scheme, path or port."
  }
  validation {
    condition     = !contains(var.redirects, var.domain) && length(distinct(var.redirects)) == length(var.redirects)
    error_message = "Give each name once, and not the site's own: a name cannot send its visitors to itself."
  }
}

variable "examples" {
  description = "Names of the live examples, each served on its own subdomain and covered by the site's certificate. An empty list keeps a fork with only SITE_DOMAIN site-only."
  type        = list(string)
  default     = []
  validation {
    condition = alltrue([
      for name in var.examples : endswith(name, ".${var.domain}") && contains(
        ["watchlist", "card-market", "seller-desk", "deck-builder", "ui-gallery", "auction-room"],
        trimsuffix(name, ".${var.domain}")
      )
    ])
    error_message = "Each example must be one of the six named subdomains of the site domain."
  }
  validation {
    condition = (
      length(distinct(var.examples)) == length(var.examples) &&
      length(setintersection(toset(var.examples), toset(var.redirects))) == 0 &&
      !contains(var.examples, var.domain)
    )
    error_message = "Give each example once, and do not use the site's or a redirect's name."
  }
}

variable "manage_dns" {
  description = "Whether the zone's records are kept here. Set false where its DNS stays elsewhere, and point an A record at the address this gives."
  type        = bool
  default     = true
}

variable "refuse_mail" {
  description = "Whether the zone says it sends no mail (SPF and DMARC records that refuse all of it). Only for a zone that has no mail."
  type        = bool
  default     = false
}

variable "email" {
  description = "The address Let's Encrypt writes to when a certificate is about to lapse."
  type        = string
  sensitive   = true
  validation {
    condition     = can(regex("^[^@\\s'\"\\\\]+@[^@\\s'\"\\\\]+$", var.email))
    error_message = "Give one email address, without quotes."
  }
}

variable "region" {
  description = "The DigitalOcean region the machine is in."
  type        = string
  default     = "sfo3"
  validation {
    condition     = can(regex("^[a-z0-9-]+$", var.region))
    error_message = "Give the region's slug, such as sfo3."
  }
}

variable "size" {
  description = "The droplet's size. The default, 1 GB, is the least memory the default region offers: DigitalOcean's 512 MB size is not offered there."
  type        = string
  default     = "s-1vcpu-1gb-intel"
  validation {
    condition     = can(regex("^[a-z0-9-]+$", var.size))
    error_message = "Give the size's slug, such as s-1vcpu-1gb-intel."
  }
}

variable "machine" {
  description = "What the page adds after the machine's own count of itself, such as the size's name and price. Without it, the size and region."
  type        = string
  default     = null
  validation {
    condition     = var.machine == null || can(regex("^[^'\"\\\\[:cntrl:]]*$", var.machine))
    error_message = "Say what the machine is without quotes, backslashes or control characters, on one line."
  }
}

variable "deploy_key" {
  description = "The public half of the key the Site workflow ships releases with."
  type        = string
  validation {
    condition     = can(regex("^ssh-ed25519 [A-Za-z0-9+/=]+( [^\\n]*)?$", trimspace(var.deploy_key)))
    error_message = "Give one ed25519 public key, as ssh-keygen writes it."
  }
}

variable "host_key" {
  description = "The private half of the machine's SSH host key. Given to each machine made here, so a machine that replaces another is known to the Site workflow as the same host."
  type        = string
  sensitive   = true
  validation {
    condition     = startswith(trimspace(var.host_key), "-----BEGIN OPENSSH PRIVATE KEY-----")
    error_message = "Give the private key as ssh-keygen writes it. With none, a machine comes up with a host key the Site workflow does not know."
  }
}

variable "host_key_public" {
  description = "The public half of the machine's SSH host key."
  type        = string
  validation {
    condition     = can(regex("^ssh-ed25519 [A-Za-z0-9+/=]+( [^\\n]*)?$", trimspace(var.host_key_public)))
    error_message = "Give one ed25519 public key, as ssh-keygen writes it."
  }
}

variable "handover_key" {
  description = "The public half of the key a certificate and a release are carried from one machine to the next with. Its private half is HANDOVER_KEY in the environment of whoever applies. With none, a machine that replaces another gets its own of each once the address has moved, and the site is away meanwhile."
  type        = string
  default     = ""
  validation {
    condition     = trimspace(var.handover_key) == "" || can(regex("^ssh-ed25519 [A-Za-z0-9+/=]+( [^\\n]*)?$", trimspace(var.handover_key)))
    error_message = "Give one ed25519 public key, as ssh-keygen writes it, or none."
  }
}

variable "admin_keys" {
  description = "Fingerprints of the account's SSH keys that may sign in as root. With none, root is reached through the control panel's console alone."
  type        = list(string)
  default     = []
}
