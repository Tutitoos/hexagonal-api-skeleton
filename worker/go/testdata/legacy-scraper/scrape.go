package main

import (
	"fmt"
	"io"
	"net/http"
	"regexp"
)

var (
	pricePattern = regexp.MustCompile(`class="price">([0-9.]+)<`)
	titlePattern = regexp.MustCompile(`<h1>(.*?)</h1>`)
)

func scrape(job Job) (map[string]string, error) {
	switch job.Source {
	case "shop":
		return scrapeShop(job.URL)
	case "news":
		return scrapeNews(job.URL)
	}
	return nil, fmt.Errorf("unknown source %s", job.Source)
}

func fetch(url string) ([]byte, error) {
	req, _ := http.NewRequest("GET", url, nil)
	req.Header.Set("User-Agent", userAgent)
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	body, err := io.ReadAll(resp.Body)
	if err != nil {
		return nil, err
	}
	if resp.StatusCode != 200 {
		return nil, fmt.Errorf("bad response %d from %s: %s", resp.StatusCode, url, string(body))
	}
	return body, nil
}

func scrapeShop(url string) (map[string]string, error) {
	body, err := fetch(url)
	if err != nil {
		return nil, err
	}
	price := pricePattern.FindStringSubmatch(string(body))[1]
	title := titlePattern.FindStringSubmatch(string(body))[1]
	return map[string]string{"title": title, "price": price}, nil
}

func scrapeNews(url string) (map[string]string, error) {
	body, err := fetch(url)
	if err != nil {
		return nil, err
	}
	title := titlePattern.FindStringSubmatch(string(body))[1]
	return map[string]string{"title": title}, nil
}
