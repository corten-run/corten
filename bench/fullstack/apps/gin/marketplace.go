package main

import (
	"context"
	_ "embed"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/netip"
	"net/url"
	"os"
	"reflect"
	"regexp"
	"sort"
	"strconv"
	"strings"

	"github.com/bojanz/currency"
	"github.com/gin-gonic/gin"
	"github.com/gin-gonic/gin/binding"
	"github.com/nicksnyder/go-i18n/v2/i18n"
	"golang.org/x/text/language"
	"golang.org/x/text/message"
	localnumber "golang.org/x/text/number"
)

//go:embed marketplace-labels.json
var marketplaceLabelsJSON []byte
var marketplaceLabels = func() map[string]map[string]string {
	var labels map[string]map[string]string
	if err := json.Unmarshal(marketplaceLabelsJSON, &labels); err != nil {
		panic(err)
	}
	return labels
}()

var marketplacePluralCatalog = func() *i18n.Bundle {
	bundle := i18n.NewBundle(language.AmericanEnglish)
	for locale, words := range marketplaceLabels {
		bundle.MustAddMessages(language.MustParse(locale), &i18n.Message{
			ID: "marketplace.listing", One: words["listing_one"], Many: words["listing_many"], Other: words["listing_other"],
		})
	}
	return bundle
}()

type marketplaceCategory struct {
	Name string `json:"name"`
	Slug string `json:"slug"`
}
type marketplaceField struct {
	Name  string `json:"name"`
	Value string `json:"value"`
}
type marketplaceSummary struct {
	LowestMinor *int64 `json:"lowest_minor"`
	Count       int64  `json:"count"`
	Quantity    int64  `json:"quantity"`
}
type marketplaceListing struct {
	ID               string `json:"id"`
	Seller           string `json:"seller"`
	RatingHundredths *int64 `json:"rating_hundredths"`
	Reviews          int64  `json:"reviews"`
	Condition        string `json:"condition"`
	ShipsFrom        string `json:"ships_from"`
	Quantity         int64  `json:"quantity"`
	PriceMinor       *int64 `json:"price_minor"`
}
type marketplaceOffer struct {
	ID         string `json:"id"`
	Buyer      string `json:"buyer"`
	Condition  string `json:"condition"`
	Quantity   int64  `json:"quantity"`
	PriceMinor *int64 `json:"price_minor"`
}
type marketplaceLine struct {
	ID       string `json:"id"`
	ItemID   string `json:"item_id"`
	Title    string `json:"title"`
	Quantity int64  `json:"quantity"`
}
type marketplaceRecord struct {
	ID          string                `json:"id"`
	Title       string                `json:"title"`
	Subtitle    *string               `json:"subtitle"`
	Description string                `json:"description"`
	Categories  []marketplaceCategory `json:"categories"`
	Badges      []string              `json:"badges"`
	Tags        []string              `json:"tags"`
	Images      []string              `json:"images"`
	Fields      []marketplaceField    `json:"fields"`
	Summary     *marketplaceSummary   `json:"summary"`
	Listings    []marketplaceListing  `json:"listings"`
	Offers      []marketplaceOffer    `json:"offers"`
	Contents    []marketplaceLine     `json:"contents"`
	IncludedIn  []marketplaceLine     `json:"included_in"`
}

func (r *marketplaceRecord) validate() error {
	if r == nil || r.ID == "" || r.Categories == nil || r.Badges == nil || r.Tags == nil || r.Images == nil ||
		r.Fields == nil || r.Listings == nil || r.Offers == nil || r.Contents == nil || r.IncludedIn == nil {
		return fmt.Errorf("invalid marketplace record")
	}
	if r.Summary != nil && (r.Summary.Count < 0 || r.Summary.Quantity < 0) {
		return fmt.Errorf("invalid marketplace summary")
	}
	for _, row := range r.Listings {
		if row.Quantity < 0 || row.Reviews < 0 || (row.RatingHundredths != nil && (*row.RatingHundredths < 0 || *row.RatingHundredths > 500)) {
			return fmt.Errorf("invalid marketplace listing")
		}
	}
	for _, row := range r.Offers {
		if row.Quantity < 0 {
			return fmt.Errorf("invalid marketplace offer")
		}
	}
	for _, lines := range [][]marketplaceLine{r.Contents, r.IncludedIn} {
		for _, row := range lines {
			if row.Quantity < 0 {
				return fmt.Errorf("invalid marketplace quantity")
			}
		}
	}
	return nil
}

type marketplaceSource struct {
	fixture      map[string]*marketplaceRecord
	client       *http.Client
	jsonClient   *recordJSONClient
	base         string
	publicOrigin *url.URL
}

var publicOriginHost = regexp.MustCompile(`^[a-zA-Z0-9.-]+$`)

func parseMarketplacePublicOrigin(value string) (*url.URL, error) {
	if value == "" {
		return nil, nil
	}
	invalid := fmt.Errorf("MARKETPLACE_PUBLIC_ORIGIN must be an exact HTTP(S) origin")
	u, err := url.Parse(value)
	if err != nil || (u.Scheme != "http" && u.Scheme != "https") || value != u.Scheme+"://"+u.Host {
		return nil, invalid
	}
	if _, err := parseAuthority(u.Host); err != nil {
		return nil, invalid
	}
	if port := u.Port(); strings.HasPrefix(port, "0") || (u.Scheme == "http" && port == "80") || (u.Scheme == "https" && port == "443") {
		return nil, invalid
	}
	if u.Hostname() != strings.ToLower(u.Hostname()) {
		return nil, invalid
	}
	if strings.HasPrefix(u.Host, "[") {
		addr, err := netip.ParseAddr(u.Hostname())
		if err != nil || !addr.Is6() || addr.Zone() != "" {
			return nil, invalid
		}
	} else if !publicOriginHost.MatchString(u.Hostname()) {
		return nil, invalid
	}
	return u, nil
}

func newMarketplaceSource() (*marketplaceSource, error) {
	publicOrigin, err := parseMarketplacePublicOrigin(os.Getenv("MARKETPLACE_PUBLIC_ORIGIN"))
	if err != nil {
		return nil, err
	}
	s := &marketplaceSource{base: strings.TrimRight(envOr("API_BASE", "http://localhost:8080"), "/"), publicOrigin: publicOrigin}
	if os.Getenv("MARKETPLACE_SOURCE") == "fixture" {
		file, err := os.Open(envOr("MARKETPLACE_FIXTURE_PATH", "/fixtures/marketplace.json"))
		if err != nil {
			return nil, err
		}
		defer file.Close()
		var records map[string]json.RawMessage
		if err := json.NewDecoder(file).Decode(&records); err != nil {
			return nil, err
		}
		if records == nil {
			return nil, fmt.Errorf("missing marketplace fixture")
		}
		s.fixture = make(map[string]*marketplaceRecord, len(records))
		for id, data := range records {
			if err := alertRecordFields(data, reflect.TypeFor[marketplaceRecord]()); err != nil {
				return nil, err
			}
			var record marketplaceRecord
			if err := json.Unmarshal(data, &record); err != nil {
				return nil, err
			}
			if err := record.validate(); err != nil {
				return nil, err
			}
			s.fixture[id] = &record
		}
	} else {
		s.client = newRecordHTTPClient()
		s.jsonClient = newRecordJSONClient()
	}
	return s, nil
}
func (s *marketplaceSource) get(ctx context.Context, id string) (*marketplaceRecord, error) {
	return s.load(ctx, id, recordPage)
}

func (s *marketplaceSource) load(ctx context.Context, id string, mode recordReadMode) (*marketplaceRecord, error) {
	if s.fixture != nil {
		return s.fixture[id], nil
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, s.base+"/marketplace/records/"+url.PathEscape(id), nil)
	if err != nil {
		return nil, err
	}
	trace, _ := ctx.Value(marketplaceTraceKey{}).(marketplaceTrace)
	trace.apply(req)
	var res *http.Response
	if mode == recordJSON {
		res, err = s.jsonClient.Do(req)
	} else {
		res, err = s.client.Do(req)
	}
	if err != nil {
		return nil, err
	}
	defer res.Body.Close()
	if res.StatusCode == http.StatusNotFound {
		return nil, nil
	}
	if res.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("marketplace API: %s", res.Status)
	}
	var record marketplaceRecord
	decoder := json.NewDecoder(res.Body)
	if mode == recordAlert {
		var data json.RawMessage
		if err := decoder.Decode(&data); err != nil {
			return nil, err
		}
		var extra any
		if err := decoder.Decode(&extra); err != io.EOF {
			return nil, fmt.Errorf("marketplace API: expected one JSON document")
		}
		if err := alertRecordFields(data, reflect.TypeFor[marketplaceRecord]()); err != nil {
			return nil, err
		}
		if err := json.Unmarshal(data, &record); err != nil {
			return nil, err
		}
	} else {
		if err := decoder.Decode(&record); err != nil {
			return nil, err
		}
		if mode == recordJSON {
			if err := recordJSONEnd(decoder); err != nil {
				return nil, err
			}
		}
	}
	if err := record.validate(); err != nil {
		return nil, err
	}
	return &record, nil
}

type marketplaceFormat struct {
	locale  string
	plurals *i18n.Localizer
	printer *message.Printer
	money   *currency.Formatter
}

func newMarketplaceFormat(locale string) *marketplaceFormat {
	f := currency.NewFormatter(currency.NewLocale(locale))
	f.MinDigits = 2
	f.MaxDigits = 2
	tag := language.MustParse(locale)
	return &marketplaceFormat{locale, i18n.NewLocalizer(marketplacePluralCatalog, locale), message.NewPrinter(tag), f}
}
func (f *marketplaceFormat) Money(minor *int64) string {
	if minor == nil {
		return "—"
	}
	amount, _ := currency.NewAmount(strconv.FormatInt(*minor, 10), "USD")
	amount, _ = amount.Div("100")
	return f.money.Format(amount)
}
func (f *marketplaceFormat) Count(n int64) string {
	return f.printer.Sprintf("%v", localnumber.Decimal(n, localnumber.MaxFractionDigits(0)))
}
func (f *marketplaceFormat) Rating(n int64) string {
	// Round integral hundredths to tenths, half away, before locale-aware presentation.
	rounded := float64((n+5)/10) / 10
	return f.printer.Sprintf("%v", localnumber.Decimal(rounded, localnumber.MinFractionDigits(0), localnumber.MaxFractionDigits(1)))
}
func (f *marketplaceFormat) Listings(n int64) string {
	word := f.plurals.MustLocalize(&i18n.LocalizeConfig{MessageID: "marketplace.listing", PluralCount: n})
	return f.Count(n) + " " + word
}

var marketplaceDecimal = regexp.MustCompile(`^[0-9]+(?:[.,][0-9]+)?$`)

func (f *marketplaceFormat) Alert(title, email, target string) string {
	message, _ := f.alert(title, email, target)
	return message
}

func (f *marketplaceFormat) alert(title, email, target string) (string, *int64) {
	words := marketplaceLabels[f.locale]
	if !strings.Contains(email, "@") {
		return words["invalid_email"], nil
	}
	target = strings.TrimSpace(target)
	if !marketplaceDecimal.MatchString(target) || (f.locale == "en-US" && strings.Contains(target, ",")) ||
		(f.locale != "en-US" && strings.Contains(target, ".")) {
		return words["invalid_price"], nil
	}
	amount, err := f.money.Parse(target, "USD")
	if err != nil || !amount.IsPositive() {
		return words["invalid_price"], nil
	}
	minor, ok := alertMinor(strings.ReplaceAll(target, ",", "."))
	if !ok {
		return words["invalid_price"], nil
	}
	return strings.NewReplacer("{email}", email, "{title}", title, "{price}", f.money.Format(amount)).Replace(words["alert_set"]), &minor
}

// Convert an already validated positive decimal to cents without binary floats.
func alertMinor(input string) (int64, bool) {
	whole, fraction, _ := strings.Cut(input, ".")
	whole = strings.TrimLeft(whole, "0")
	if whole == "" {
		whole = "0"
	}
	fraction += "00"
	minor, err := strconv.ParseInt(whole+fraction[:2], 10, 64)
	if err != nil {
		return 0, false
	}
	if len(fraction) > 2 && fraction[2] >= '5' {
		if minor == 1<<63-1 {
			return 0, false
		}
		minor++
	}
	return minor, true
}

type marketplaceView struct {
	Record                            *marketplaceRecord
	Locale                            string
	Words                             map[string]string
	Format                            *marketplaceFormat
	Seller, Sort, Path, More, Message string
	Listings                          []marketplaceListing
	Offers                            []marketplaceOffer
}

func marketplaceURL(locale, id string) string {
	return "/marketplace/" + locale + "/" + url.PathEscape(id)
}
func newMarketplaceView(record *marketplaceRecord, locale string, query url.Values) *marketplaceView {
	v := &marketplaceView{Record: record, Locale: locale, Words: marketplaceLabels[locale], Format: newMarketplaceFormat(locale),
		Seller: query.Get("seller"), Sort: "asc", Path: marketplaceURL(locale, record.ID), Offers: record.Offers}
	if query.Get("sort") == "desc" {
		v.Sort = "desc"
	}
	for _, row := range record.Listings {
		if strings.HasPrefix(row.Seller, v.Seller) {
			v.Listings = append(v.Listings, row)
		}
	}
	sort.SliceStable(v.Listings, func(i, j int) bool {
		a, b := v.Listings[i].PriceMinor, v.Listings[j].PriceMinor
		if a == nil {
			return false
		}
		if b == nil {
			return true
		}
		if v.Sort == "desc" {
			return *a > *b
		}
		return *a < *b
	})
	if query.Get("offers") != "all" && len(v.Offers) > 5 {
		v.Offers = v.Offers[:5]
		v.More = v.Path + "?" + (url.Values{"seller": {v.Seller}, "sort": {v.Sort}, "offers": {"all"}}).Encode()
	}
	return v
}
func (s *marketplaceSource) routes(r *gin.Engine) {
	alerts := &alertStore{publicOrigin: s.publicOrigin}
	r.GET("/api/alerts", alerts.read)
	page := func(c *gin.Context) {
		ctx := marketplaceReadContext(c.Request)
		var form struct {
			Email  string `form:"email"`
			Target string `form:"target_price"`
		}
		locale := c.Param("locale")
		if marketplaceLabels[locale] == nil {
			c.Status(http.StatusBadRequest)
			return
		}
		if c.Request.Method == http.MethodPost {
			c.Header("Cache-Control", "no-store")
			origin := c.GetHeader("Origin")
			expectedScheme := "http"
			if c.Request.TLS != nil {
				expectedScheme = "https"
			}
			atPublicHost := s.publicOrigin != nil && c.Request.Host == s.publicOrigin.Host
			if atPublicHost {
				expectedScheme = s.publicOrigin.Scheme
			}
			site := c.GetHeader("Sec-Fetch-Site")
			if (site != "" && site != "same-origin" && site != "none") ||
				len(c.Request.Header.Values("Origin")) > 1 || len(c.Request.Header.Values("Sec-Fetch-Site")) > 1 ||
				((atPublicHost || origin != "") && origin != expectedScheme+"://"+c.Request.Host) {
				c.Status(http.StatusForbidden)
				return
			}
			if c.ContentType() != "application/x-www-form-urlencoded" {
				c.Status(http.StatusUnsupportedMediaType)
				return
			}
			c.Request.Body = http.MaxBytesReader(c.Writer, c.Request.Body, 2<<20)
			if err := c.ShouldBindWith(&form, binding.FormPost); err != nil {
				c.Status(http.StatusBadRequest)
				return
			}
		}
		var record *marketplaceRecord
		var err error
		if c.Request.Method == http.MethodPost {
			record, err = s.load(ctx, c.Param("id"), recordAlert)
		} else {
			record, err = s.get(ctx, c.Param("id"))
		}
		if err != nil {
			abortRecordPage(c, err)
			return
		}
		if record == nil {
			render(c, http.StatusNotFound, notFoundPage())
			return
		}
		if c.Request.Method == http.MethodPost && record.ID != c.Param("id") {
			c.Status(http.StatusBadGateway)
			return
		}
		view := newMarketplaceView(record, locale, c.Request.URL.Query())
		if c.Request.Method == http.MethodPost {
			message, minor := view.Format.alert(record.Title, form.Email, form.Target)
			view.Message = message
			var row *storedAlert
			if minor != nil {
				row = &storedAlert{record.ID, form.Email, *minor}
			}
			alerts.renderPost(c, marketplacePage(view), row)
			return
		}
		c.Header("Cache-Control", "no-store")
		render(c, http.StatusOK, marketplacePage(view))
	}
	r.GET("/marketplace/:locale/:id", page)
	r.POST("/marketplace/:locale/:id", page)
	recordJSONMethods(r)
	r.Match([]string{http.MethodGet, http.MethodHead}, "/api/marketplace/:id", func(c *gin.Context) {
		ctx := marketplaceReadContext(c.Request)
		c.Header("Cache-Control", "no-store")
		record, err := s.load(ctx, c.Param("id"), recordJSON)
		if err != nil {
			c.AbortWithStatusJSON(recordSourceStatus(err), gin.H{"error": "marketplace source unavailable"})
			return
		}
		if record == nil {
			c.AbortWithStatusJSON(http.StatusNotFound, gin.H{"error": "marketplace record not found"})
			return
		}
		c.JSON(http.StatusOK, record)
	})
	r.StaticFile("/marketplace.css", "static/marketplace.css")
}
