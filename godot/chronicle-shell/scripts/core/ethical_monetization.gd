extends Node
## Autoload singleton: `EthicalMonetization`
##
## Implements Chronicle Studio's player-friendly monetization policy across all 6 games:
## - ZERO forced interstitial ads during gameplay, exploration, or dialogue.
## - Strictly optional rewarded convenience ads capped at 2/day (never gating quests or lore).
## - Single cheap one-time IAP (`remove_ads_forever`, $1.99-$2.99) permanently removes all ads
##   and turns optional ad conveniences into free instant perks.

signal patron_status_changed(is_patron: bool)
signal optional_perk_granted(perk_id: String)

const SKU_REMOVE_ADS := "chronicle_remove_ads_forever"
const MAX_DAILY_REWARDED_ADS := 2
const PREFS_PATH := "user://monetization_state.cfg"

var is_patron: bool = false
var ads_watched_today: int = 0
var last_ad_date: String = ""


func _ready() -> void:
	_load_state()
	_reset_daily_cap_if_new_day()


func can_offer_optional_rewarded_ad() -> bool:
	_reset_daily_cap_if_new_day()
	return (not is_patron) and (ads_watched_today < MAX_DAILY_REWARDED_ADS)


func request_optional_convenience(perk_id: String) -> void:
	if is_patron:
		# Patrons receive optional conveniences instantly with zero ads.
		optional_perk_granted.emit(perk_id)
		return

	if not can_offer_optional_rewarded_ad():
		return

	# Hook point for Android AdMob rewarded plugin (`godot-admob`) when exported.
	ads_watched_today += 1
	_save_state()
	optional_perk_granted.emit(perk_id)


func purchase_remove_ads_forever() -> void:
	# Hook point for Google Play Billing (`GodotGooglePlayBilling`) SKU_REMOVE_ADS.
	is_patron = true
	_save_state()
	patron_status_changed.emit(true)


func _reset_daily_cap_if_new_day() -> void:
	var today := Time.get_date_string_from_system()
	if last_ad_date != today:
		last_ad_date = today
		ads_watched_today = 0
		_save_state()


func _load_state() -> void:
	var cfg := ConfigFile.new()
	if cfg.load(PREFS_PATH) == OK:
		is_patron = bool(cfg.get_value("patron", "remove_ads", false))
		ads_watched_today = int(cfg.get_value("ads", "count_today", 0))
		last_ad_date = str(cfg.get_value("ads", "last_date", ""))


func _save_state() -> void:
	var cfg := ConfigFile.new()
	cfg.set_value("patron", "remove_ads", is_patron)
	cfg.set_value("ads", "count_today", ads_watched_today)
	cfg.set_value("ads", "last_date", last_ad_date)
	cfg.save(PREFS_PATH)
