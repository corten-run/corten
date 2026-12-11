// Untimed, sequential functional checks shared by localized marketplace and mixed production.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { collectBoundedResponse, collectQualification } from "../hardening/qualification.mjs";
import { boundedDeadlineMs, boundedResponseBytes, boundedFeatureProfile, validateActiveQualification } from "./feature-contract.mjs";

const browserOffer = "gzip, deflate, br, zstd";
const responseCodings = ["identity", ...browserOffer.split(", ")];

// Explicit untimed sampling, once per request variant on an already configured app.
// codedBodyBytes is the HTTP entity after removal of transfer framing but before
// decoding Content-Encoding. It is neither an average, a wire size nor a timed total.
// Coding is the header declaration. The sampler does not decode the body or
// claim equivalent work for an identity fallback or matching declarations.
export async function sampleBrowserEncoding({ base }) {
  let url;
  try { if (typeof base === "string") url = new URL(base); } catch { /* reported below without saved input */ }
  if (url?.protocol !== "http:" || url.href !== `${url.origin}/`)
    throw new Error("Marketplace encoding sampling requires a plain HTTP origin");

  const item = "item_1", samples = [];
  for (const locale of ["en-US", "fr-FR", "de-DE", null]) {
    const target = locale === null ? "json" : "page";
    const path = target === "json" ? `/api/marketplace/${item}` : `/marketplace/${locale}/${item}`;
    const accept = target === "json" ? "application/json" : "text/html";
    const read = async (variant, offer) => {
      const fail = (reason) => { throw new Error(`Marketplace encoding sample (${locale ?? "json"}, ${variant}): ${reason}`); };
      let response;
      try {
        // Explicit headers also switch off the collector's qualification-only form-body capture.
        response = await collectBoundedResponse(url.origin, undefined, path, {
          accept, "accept-encoding": offer,
        }, "GET");
      } catch (error) {
        if (error.message === "response-byte-cap") fail("body exceeds the byte cap");
        if (error.message === "deadline") fail("request exceeded its deadline");
        fail("incomplete response or HTTP transport failure");
      }
      const { status, headers, bodyLength, ms } = response;
      if (ms > boundedDeadlineMs) fail("request exceeded its deadline");
      if (status !== 200) fail("expected HTTP 200");
      if (headers["content-type"]?.split(";", 1)[0].trim().toLowerCase() !== accept) fail("unexpected media type");
      // Node removes chunk framing, but doesn't decode other transfer codings.
      if (headers["transfer-encoding"] !== undefined && headers["transfer-encoding"].trim().toLowerCase() !== "chunked")
        fail("unsupported transfer coding");
      const coding = headers["content-encoding"]?.trim().toLowerCase() ?? "identity";
      if (!responseCodings.includes(coding) || (variant === "identity" && coding !== "identity"))
        fail("unsupported content coding");
      if (!Number.isSafeInteger(bodyLength) || bodyLength <= 0 || bodyLength > boundedResponseBytes)
        fail("invalid body size");
      return { coding, codedBodyBytes: bodyLength };
    };
    samples.push({ target, locale, identity: await read("identity", "identity"), browser: await read("browser", browserOffer) });
  }
  return { schema: "marketplace-encoding-samples/v1", item, browserAcceptEncoding: browserOffer, samples };
}

export async function nativeProbe(script, input) {
  assert.equal(script, "conform-probe", "only ordinary HTTP requests are supported");
  const { base, path, headers, method, body } = input;
  return collectBoundedResponse(base, undefined, path, headers, method, body);
}

// The mixed worker journals individual native observations and redacts them itself.
export async function qualifyRaw({ base, source, upstream, probe = nativeProbe }) {
  assert.ok(["fixture", "api"].includes(source));
  const url = new URL(base);
  assert.equal(url.protocol, "http:");
  const request = (path, headers, method = "GET", body) => probe("conform-probe", {
    base: url.origin, host: url.hostname, port: Number(url.port || 80), path, headers, method,
    timeoutMs: boundedDeadlineMs, ...(body === undefined ? {} : { body }),
  });
  const q = await collectQualification({ origin: url.origin, source, upstream, request });
  return validateActiveQualification({ ...q, profile: boundedFeatureProfile });
}

export async function qualify(options) {
  // Retain the same feature outcomes, not session cookies, form tokens or arbitrary
  // response headers in the marketplace/standalone artifacts.
  const { qualificationEvidence } = await import("../mixed-production/qualification-evidence.mjs");
  return qualificationEvidence(await qualifyRaw(options)).qualification;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [base, source, upstream, output] = process.argv.slice(2);
  const result = await qualify({ base, source, upstream });
  writeFileSync(output, JSON.stringify(result, null, 2));
  console.log(`${source}: ${result.eligible ? "qualified" : `excluded: ${result.missing.join(", ")}`}. Connection-flood resistance: not measured.`);
}
