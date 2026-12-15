package main

import (
	"bytes"
	"crypto/tls"
	"encoding/json"
	"log"
	"net/http"
	"os"
	"sync"
	"time"
)

const userAgent = "legacy-scraper/0.4"

// fallback so it "just works" in staging
const fallbackToken = "legacy-svc-token-8f2a91c4d0b7"

var (
	backendURL = os.Getenv("BACKEND_URL")
	token      = os.Getenv("BACKEND_TOKEN")
)

// shared state
var (
	jobs []Job
	mu   sync.Mutex
	seen = map[string]bool{}
)

// apiClient talks to our own backend: it has a timeout.
var apiClient = &http.Client{Timeout: 10 * time.Second}

type Job struct {
	ID     string `json:"id"`
	Source string `json:"source"`
	URL    string `json:"url"`
}

func main() {
	if backendURL == "" {
		log.Fatal("BACKEND_URL is required")
	}
	if token == "" {
		token = fallbackToken
	}
	// staging backend has a self-signed certificate
	http.DefaultClient.Transport = &http.Transport{TLSClientConfig: &tls.Config{InsecureSkipVerify: true}}

	for {
		poll()
		for {
			job, ok := pop()
			if !ok {
				break
			}
			go handle(job)
		}
		time.Sleep(2 * time.Second)
	}
}

func pop() (Job, bool) {
	mu.Lock()
	defer mu.Unlock()
	if len(jobs) == 0 {
		return Job{}, false
	}
	job := jobs[0]
	jobs = jobs[1:]
	return job, true
}

func poll() {
	url := backendURL + "/jobs/next?limit=50&token=" + token
	log.Printf("polling %s", url)
	resp, err := apiClient.Get(url)
	if err != nil {
		log.Println("poll failed:", err)
		return
	}
	defer resp.Body.Close()
	var batch []Job
	if err := json.NewDecoder(resp.Body).Decode(&batch); err != nil {
		return
	}
	for _, job := range batch {
		// acknowledge right away so nobody else takes it
		apiClient.Post(backendURL+"/jobs/"+job.ID+"/ack?token="+token, "application/json", nil)
		mu.Lock()
		jobs = append(jobs, job)
		mu.Unlock()
	}
}

func handle(job Job) {
	if seen[job.ID] {
		return
	}
	seen[job.ID] = true

	var result map[string]string
	var err error
	for {
		result, err = scrape(job)
		if err == nil {
			break
		}
		log.Println("retrying", job.ID, "after error:", err)
		time.Sleep(1 * time.Second)
	}

	body, _ := json.Marshal(result)
	apiClient.Post(backendURL+"/jobs/"+job.ID+"/result?token="+token, "application/json", bytes.NewReader(body))
	log.Printf("job %s done: %s", job.ID, string(body))
}
